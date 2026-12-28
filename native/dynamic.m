#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import "events.h"

// Apple's desktop XMP fields are base64-encoded property lists. Only export
// the indices used for timed and appearance-based playback to Rust.
char *moneta_schedule(const char *path, size_t *count) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        CGImageSourceRef source = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (!source)
            return NULL;
        *count = CGImageSourceGetCount(source);
        CGImageMetadataRef metadata = *count > 1 ? CGImageSourceCopyMetadataAtIndex(source, 0, NULL) : NULL;
        CFRelease(source);
        if (!metadata)
            return NULL;
        char *result = NULL;
        for (NSString *key in @[@"apple_desktop:h24", @"apple_desktop:solar", @"apple_desktop:apr"]) {
            NSString *value = CFBridgingRelease(CGImageMetadataCopyStringValueWithPath(
                metadata, NULL, (__bridge CFStringRef)key));
            if (!value)
                continue;
            NSData *data = [[NSData alloc] initWithBase64EncodedString:value
                                                              options:NSDataBase64DecodingIgnoreUnknownCharacters];
            if (!data)
                continue;
            id plist = [NSPropertyListSerialization propertyListWithData:data options:0 format:nil error:nil];
            if (![plist isKindOfClass:NSDictionary.class])
                continue;
            NSMutableDictionary *fields = [NSMutableDictionary dictionary];
            for (NSString *field in @[@"ti", @"ap", @"l", @"d"])
                fields[field] = plist[field];
            if (!fields.count || ![NSJSONSerialization isValidJSONObject:fields])
                continue;
            NSData *json = [NSJSONSerialization dataWithJSONObject:fields options:0 error:nil];
            if (json.length) {
                result = strndup(json.bytes, json.length);
                break;
            }
        }
        CFRelease(metadata);
        return result;
    }
}

double moneta_day_clock(double *seconds) {
    @autoreleasepool {
        CFAbsoluteTime now = CFAbsoluteTimeGetCurrent();
        NSInteger offset = NSTimeZone.localTimeZone.secondsFromGMT;
        *seconds = fmod(now + offset, 86400.0);
        return now - *seconds;
    }
}

void moneta_wake_at(double deadline) {
    static NSTimer *timer;
    if (!timer && !deadline)
        return;
    @autoreleasepool {
        [timer invalidate];
        timer = nil;
        if (!deadline)
            return;
        NSDate *date = [NSDate dateWithTimeIntervalSinceReferenceDate:deadline];
        NSDate *transition = NSTimeZone.localTimeZone.nextDaylightSavingTimeTransition;
        if (transition)
            date = [date earlierDate:transition];
        timer = [[NSTimer alloc] initWithFireDate:date interval:0 repeats:NO block:^(NSTimer *fired) {
            (void)fired;
            moneta_signal();
        }];
        [NSRunLoop.mainRunLoop addTimer:timer forMode:NSDefaultRunLoopMode];
    }
}
