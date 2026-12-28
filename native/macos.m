#import <AppKit/AppKit.h>
#import <fcntl.h>
#import <unistd.h>
#import "events.h"

// All callbacks and CFRunLoop calls run on the command's main thread.
static bool changed;

void moneta_signal(void) {
    changed = true;
    CFRunLoopStop(CFRunLoopGetMain());
}

static uint64_t desktopGeneration;

uint64_t moneta_desktop_generation(void) {
    return desktopGeneration;
}

// The store is often replaced before the Space transition finishes. Coalesce
// the burst of store and display events and resolve the new window once.
void moneta_desktop_changed(void) {
    static NSTimer *pending;
    [pending invalidate];
    pending = [NSTimer scheduledTimerWithTimeInterval:0.5 repeats:NO block:^(NSTimer *timer) {
        (void)timer;
        ++desktopGeneration;
        moneta_signal();
    }];
}

void moneta_subscribe(bool wallpaper) {
    @autoreleasepool {
        moneta_observe_appearance();
        void (^signal)(NSNotification *) = ^(NSNotification *note) {
            (void)note;
            moneta_signal();
        };
        void (^refresh)(NSNotification *) = ^(NSNotification *note) {
            (void)note;
            moneta_desktop_changed();
        };
        NSNotificationCenter *workspace = NSWorkspace.sharedWorkspace.notificationCenter;
        for (NSString *name in @[NSWorkspaceDidWakeNotification, NSWorkspaceScreensDidWakeNotification,
                                 NSWorkspaceSessionDidBecomeActiveNotification]) {
            [workspace addObserverForName:name object:nil queue:NSOperationQueue.mainQueue
                               usingBlock:wallpaper ? refresh : signal];
        }
        for (NSString *name in @[NSSystemClockDidChangeNotification, NSSystemTimeZoneDidChangeNotification]) {
            [NSNotificationCenter.defaultCenter addObserverForName:name object:nil
                                                             queue:NSOperationQueue.mainQueue usingBlock:signal];
        }
        if (!wallpaper)
            return;
        [workspace addObserverForName:NSWorkspaceActiveSpaceDidChangeNotification object:nil
                                queue:NSOperationQueue.mainQueue usingBlock:refresh];
        [workspace addObserverForName:NSWorkspaceDidLaunchApplicationNotification object:nil
                                queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note) {
            NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
            if ([app.bundleIdentifier isEqual:@"com.apple.wallpaper.agent"] ||
                [app.bundleIdentifier isEqual:@"com.apple.dock"])
                moneta_desktop_changed();
        }];
        [NSDistributedNotificationCenter.defaultCenter addObserverForName:@"com.apple.desktop"
            object:@"BackgroundChanged" queue:NSOperationQueue.mainQueue usingBlock:refresh];
        [NSNotificationCenter.defaultCenter
            addObserverForName:NSApplicationDidChangeScreenParametersNotification
                        object:nil queue:NSOperationQueue.mainQueue usingBlock:refresh];
    }
}

void *moneta_observe(const char *path) {
    int fd = open(path, O_EVTONLY | O_CLOEXEC);
    if (fd < 0)
        return NULL;
    unsigned long mask = DISPATCH_VNODE_DELETE | DISPATCH_VNODE_WRITE | DISPATCH_VNODE_EXTEND |
                         DISPATCH_VNODE_ATTRIB | DISPATCH_VNODE_RENAME | DISPATCH_VNODE_REVOKE;
    dispatch_source_t source = dispatch_source_create(DISPATCH_SOURCE_TYPE_VNODE, fd, mask, dispatch_get_main_queue());
    if (!source) {
        close(fd);
        return NULL;
    }
    // Photos opens both the visible photo and a prefetch during one transition.
    bool desktop = strstr(path, "/com.apple.wallpaper/Store") ||
                   strstr(path, ".photoslibrary/originals/");
    dispatch_source_set_event_handler(source, ^{
        if (desktop)
            moneta_desktop_changed();
        else
            moneta_signal();
    });
    dispatch_source_set_cancel_handler(source, ^{ close(fd); });
    dispatch_activate(source);
    return (__bridge_retained void *)source;
}

void moneta_unobserve(void *token) {
    dispatch_source_t source = (__bridge_transfer dispatch_source_t)token;
    dispatch_source_cancel(source);
}

void moneta_wait(void) {
    @autoreleasepool {
        // Desktop notifications and vnode callbacks both wake this run loop.
        if (!changed)
            CFRunLoopRun();
        changed = false;
    }
}

void moneta_free(void *ptr) {
    free(ptr);
}
