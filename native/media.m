#import <AVFoundation/AVFoundation.h>
#import <ImageIO/ImageIO.h>

// Downloaded aerials sometimes have a movie but no local preview. Request
// one still at the start of the file and bound the wait for a damaged asset.
static CGImageRef copyMovieStill(NSURL *url) {
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    AVAssetImageGenerator *generator = [AVAssetImageGenerator assetImageGeneratorWithAsset:asset];
    generator.appliesPreferredTrackTransform = YES;
    generator.maximumSize = CGSizeMake(1440, 1440);
    dispatch_semaphore_t ready = dispatch_semaphore_create(0);
    // ARC owns the frame even when the callback arrives after cancellation.
    __block id still = nil;
    [generator generateCGImagesAsynchronouslyForTimes:@[[NSValue valueWithCMTime:kCMTimeZero]]
        completionHandler:^(CMTime requested, CGImageRef image, CMTime actual,
                            AVAssetImageGeneratorResult result, NSError *error) {
            (void)requested;
            (void)actual;
            (void)error;
            if (result == AVAssetImageGeneratorSucceeded)
                still = (__bridge id)image;
            dispatch_semaphore_signal(ready);
        }];
    if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC))) {
        [generator cancelAllCGImageGeneration];
        return NULL;
    }
    return still ? CGImageRetain((__bridge CGImageRef)still) : NULL;
}

unsigned char *moneta_image(const char *path, size_t first, int *width, int *height, int *frames) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        BOOL movie = first == 0 && [@[@"mov", @"mp4", @"m4v"] containsObject:url.pathExtension.lowercaseString];
        CGImageSourceRef source = movie ? NULL : CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (!movie && !source)
            return NULL;
        NSString *type = source ? (__bridge NSString *)CGImageSourceGetType(source) : nil;
        BOOL animation = type && [@[@"com.compuserve.gif", @"public.png", @"org.webmproject.webp"] containsObject:type];
        size_t count = animation ? MIN(CGImageSourceGetCount(source), 300) : 1;
        unsigned char *result = NULL;
        size_t w = 0, h = 0;
        *frames = 0;
        for (size_t i = 0; i < count; ++i) {
            CGImageRef image = movie ? copyMovieStill(url) : CGImageSourceCreateImageAtIndex(source, first + i, NULL);
            if (!image)
                break;
            if (i == 0) {
                w = CGImageGetWidth(image);
                h = CGImageGetHeight(image);
                if (w == 0 || h == 0 || w > 32768 || h > 32768 || w * h * count > (1u << 28)) {
                    CGImageRelease(image);
                    break;
                }
                result = malloc(w * h * 4 * count);
                if (!result) {
                    CGImageRelease(image);
                    break;
                }
            }
            CGColorSpaceRef sourceSpace = CGImageGetColorSpace(image);
            CGColorSpaceRef space = sourceSpace && CGColorSpaceGetModel(sourceSpace) == kCGColorSpaceModelRGB
                ? CGColorSpaceRetain(sourceSpace) : CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            unsigned char *frame = result + i * w * h * 4;
            memset(frame, 0, w * h * 4);
            CGContextRef context = CGBitmapContextCreate(frame, w, h, 8, w * 4, space,
                kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
            CGColorSpaceRelease(space);
            if (context) {
                CGContextSetBlendMode(context, kCGBlendModeCopy);
                CGContextDrawImage(context, CGRectMake(0, 0, w, h), image);
                CGContextRelease(context);
                ++*frames;
            }
            CGImageRelease(image);
            if (!context)
                break;
        }
        if (source)
            CFRelease(source);
        if (*frames == 0) {
            free(result);
            return NULL;
        }
        *width = (int)w;
        *height = (int)h;
        return result;
    }
}
