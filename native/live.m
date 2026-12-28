#import <Foundation/Foundation.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <unistd.h>
#import "events.h"

// A wallpaper window may sit just above the base desktop layer during a
// transition. Never broaden a missing match to a display capture.
static SCWindow *wallpaperWindow(NSArray<SCWindow *> *windows) API_AVAILABLE(macos(12.3)) {
    CGRect screen = CGDisplayBounds(CGMainDisplayID());
    CGWindowLevel desktop = CGWindowLevelForKey(kCGDesktopWindowLevelKey);
    CGWindowLevel icons = CGWindowLevelForKey(kCGDesktopIconWindowLevelKey);
    SCWindow *best = nil;
    for (SCWindow *window in windows) {
        if (!window.isOnScreen || window.windowLayer < desktop || window.windowLayer >= icons ||
            !CGRectContainsRect(window.frame, CGRectInset(screen, 1, 1)))
            continue;
        NSString *owner = window.owningApplication.bundleIdentifier.lowercaseString;
        if (![owner isEqual:@"com.apple.wallpaper.agent"] &&
            ![owner hasPrefix:@"com.apple.wallpaper.extension."] &&
            !([owner isEqual:@"com.apple.dock"] && window.windowLayer == desktop))
            continue;
        if (!best || window.windowLayer > best.windowLayer)
            best = window;
    }
    return best;
}

// Compare with the last accepted frame, so slow colour changes accumulate.
// WindowServer supplies padded BGRA rows. The colour engine consumes packed RGBA.
bool moneta_convert_frame(const uint8_t *src, size_t stride, size_t width, size_t height,
                          const uint8_t *previous, uint8_t *rgba) {
    if (!src || !rgba || !width || !height || width > 1024 || height > 1024 || stride < width * 4)
        return false;
    uint64_t difference = 0;
    size_t opaque = 0;
    for (size_t y = 0; y < height; ++y) {
        const uint8_t *row = src + y * stride;
        for (size_t x = 0; x < width; ++x) {
            const uint8_t *pixel = row + x * 4;
            size_t i = (y * width + x) * 4;
            rgba[i] = pixel[2];
            rgba[i + 1] = pixel[1];
            rgba[i + 2] = pixel[0];
            rgba[i + 3] = pixel[3];
            opaque += pixel[3] == 255;
            if (previous) {
                for (int c = 0; c < 3; ++c)
                    difference += abs(rgba[i + c] - previous[i + c]);
            }
        }
    }
    return opaque && (!previous || difference >= 5 * 3 * width * height);
}

API_AVAILABLE(macos(12.3))
@interface MonetaWallpaper : NSObject <SCStreamOutput, SCStreamDelegate>
@property(nonatomic, strong) SCStream *stream;
@property(nonatomic, strong) NSData *frame;
@property(nonatomic, copy) NSString *failure;
@property(nonatomic) uint64_t generation;
@property(nonatomic) uint64_t request;
@property(nonatomic) CGWindowID windowID;
@property(nonatomic) CGSize windowSize;
@property(nonatomic) BOOL fresh;
@property(nonatomic) BOOL starting;
@property(nonatomic) BOOL suspended;
@property(nonatomic) BOOL userStopped;
- (void)start;
- (void)close;
@end

@implementation MonetaWallpaper

- (void)close {
    SCStream *old = self.stream;
    self.stream = nil;
    self.frame = nil;
    self.fresh = NO;
    self.suspended = NO;
    [old stopCaptureWithCompletionHandler:nil];
}

- (void)ready {
    if (self.starting)
        CFRunLoopStop(CFRunLoopGetMain());
    else
        moneta_signal();
}

- (void)fail:(NSString *)message {
    self.failure = message;
    [self close];
    [self ready];
}

- (void)attach:(SCWindow *)window {
    if (self.stream && self.windowID == window.windowID && CGSizeEqualToSize(self.windowSize, window.frame.size)) {
        [self ready];
        return;
    }
    [self close];
    self.windowID = window.windowID;
    self.windowSize = window.frame.size;
    SCContentFilter *filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:window];
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    CGSize size = window.frame.size;
    double scale = MIN(1.0, 512.0 / MAX(size.width, size.height));
    config.width = MAX(2, lround(size.width * scale));
    config.height = MAX(2, lround(size.height * scale));
    config.pixelFormat = kCVPixelFormatType_32BGRA;
    config.colorSpaceName = kCGColorSpaceSRGB;
    config.showsCursor = NO;
    config.minimumFrameInterval = CMTimeMake(1, 1);
    config.queueDepth = 3;
    SCStream *stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:self];
    NSError *error = nil;
    if (![stream addStreamOutput:self type:SCStreamOutputTypeScreen
               sampleHandlerQueue:dispatch_get_main_queue() error:&error]) {
        [self fail:error.localizedDescription ?: @"cannot attach to the wallpaper window"];
        return;
    }
    self.stream = stream;
    [stream startCaptureWithCompletionHandler:^(NSError *problem) {
        if (problem)
            dispatch_async(dispatch_get_main_queue(), ^{
                if (stream == self.stream)
                    [self fail:problem.localizedDescription];
            });
    }];
}

- (void)start {
    self.failure = nil;
    self.generation = moneta_desktop_generation();
    if (!CGPreflightScreenCaptureAccess() &&
        (self.request || !isatty(STDIN_FILENO) || !CGRequestScreenCaptureAccess())) {
        [self close];
        self.failure = @"--live requires Screen Recording permission. Run 'moneta palette --live' in a terminal, allow access in System Settings > Privacy & Security, then restart Moneta.";
        return;
    }
    self.starting = YES;
    uint64_t request = ++self.request;
    __block BOOL selecting = YES;
    [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:YES
        completionHandler:^(SCShareableContent *content, NSError *error) {
            dispatch_async(dispatch_get_main_queue(), ^{
                if (!self.starting || request != self.request)
                    return;
                selecting = NO;
                SCWindow *window = wallpaperWindow(content.windows);
                if (window)
                    [self attach:window];
                else
                    [self fail:error.localizedDescription ?: @"no shareable system wallpaper window on the primary display. Try --image PATH"];
            });
        }];

    // Run the main queue until the first frame or an error. File and Space
    // notifications can interrupt this wait without consuming the deadline.
    NSTimeInterval deadline = NSProcessInfo.processInfo.systemUptime + 6.0;
    while ((selecting || !self.frame) && !self.failure) {
        double remaining = deadline - NSProcessInfo.processInfo.systemUptime;
        if (remaining <= 0 || CFRunLoopRunInMode(kCFRunLoopDefaultMode, remaining, false) == kCFRunLoopRunFinished) {
            self.failure = @"timed out waiting for a wallpaper frame";
            [self close];
            break;
        }
    }
    self.starting = NO;
}

- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (stream != self.stream)
            return;
        self.stream = nil;
        self.userStopped = error.code == SCStreamErrorUserStopped || error.code == SCStreamErrorUserDeclined;
        self.failure = error.localizedDescription;
        // A destroyed wallpaper window needs a new content filter. A stop
        // requested through the system UI lasts until the user restarts us.
        if (self.starting || self.userStopped)
            [self ready];
        else
            moneta_desktop_changed();
    });
}

- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample
        ofType:(SCStreamOutputType)type {
    if (stream != self.stream || type != SCStreamOutputTypeScreen || !CMSampleBufferIsValid(sample))
        return;
    NSArray *attachments = (__bridge NSArray *)CMSampleBufferGetSampleAttachmentsArray(sample, false);
    NSNumber *status = attachments.firstObject[SCStreamFrameInfoStatus];
    // Some Space changes hide the old window without destroying it. Check
    // the currently visible window once when the stream becomes suspended.
    if (status.integerValue == SCFrameStatusSuspended && !self.suspended) {
        self.suspended = YES;
        moneta_desktop_changed();
    }
    if (!status || status.integerValue != SCFrameStatusComplete)
        return;
    self.suspended = NO;
    CVPixelBufferRef buffer = CMSampleBufferGetImageBuffer(sample);
    if (!buffer || CVPixelBufferGetPixelFormatType(buffer) != kCVPixelFormatType_32BGRA)
        return;
    size_t w = CVPixelBufferGetWidth(buffer), h = CVPixelBufferGetHeight(buffer);
    if (!w || !h || w > 1024 || h > 1024 || CVPixelBufferLockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly))
        return;
    NSMutableData *rgba = [[NSMutableData alloc] initWithLength:w * h * 4];
    const uint8_t *previous = self.frame.length == rgba.length ? self.frame.bytes : NULL;
    bool changed = moneta_convert_frame(CVPixelBufferGetBaseAddress(buffer), CVPixelBufferGetBytesPerRow(buffer),
                                        w, h, previous, rgba.mutableBytes);
    CVPixelBufferUnlockBaseAddress(buffer, kCVPixelBufferLock_ReadOnly);
    if (changed) {
        self.frame = rgba;
        self.fresh = YES;
        [self ready];
    }
}
@end

void *moneta_live_create(void) {
    if (@available(macOS 12.3, *))
        return (__bridge_retained void *)[MonetaWallpaper new];
    return NULL;
}

char *moneta_live_read(void *token, const uint8_t **pixels, size_t *count) {
    @autoreleasepool {
        if (@available(macOS 12.3, *)) {
            MonetaWallpaper *wallpaper = (__bridge MonetaWallpaper *)token;
            if (!wallpaper.userStopped && (!wallpaper.stream || wallpaper.generation != moneta_desktop_generation()))
                [wallpaper start];
            if (wallpaper.failure)
                return strdup(wallpaper.failure.UTF8String);
            if (wallpaper.fresh) {
                *pixels = wallpaper.frame.bytes;
                *count = wallpaper.frame.length / 4;
                wallpaper.fresh = NO;
            }
            return NULL;
        }
        return strdup("--live requires macOS 12.3 or later");
    }
}

void moneta_live_destroy(void *token) {
    @autoreleasepool {
        if (@available(macOS 12.3, *)) {
            MonetaWallpaper *wallpaper = (__bridge_transfer MonetaWallpaper *)token;
            [wallpaper close];
        }
    }
}
