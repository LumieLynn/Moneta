#import <AppKit/AppKit.h>
#import "events.h"

// A command-line process has no NSApplicationMain. Keep AppKit on the
// command's main thread and let the existing CFRunLoop deliver its changes.
static NSApplication *backgroundApplication(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        [NSApplication.sharedApplication setActivationPolicy:NSApplicationActivationPolicyProhibited];
    });
    return NSApp;
}

static bool preferredDark(void) {
    return [[NSUserDefaults.standardUserDefaults stringForKey:@"AppleInterfaceStyle"] isEqual:@"Dark"];
}

static bool effectiveDark(void) {
    NSApplication *app = backgroundApplication();
    // Without a WindowServer connection AppKit can report Aqua in both modes.
    if (!app.appearance && !NSScreen.screens.count)
        return preferredDark();
    NSAppearanceName match = [app.effectiveAppearance bestMatchFromAppearancesWithNames:
        @[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
    return [match isEqualToString:NSAppearanceNameDarkAqua];
}

@interface MonetaAppearanceObserver : NSObject
@property(nonatomic) bool dark;
@property(nonatomic) bool lastEffective;
@property(nonatomic) bool lastPreference;
@property(nonatomic) NSNumber *lastStored;
@end

// KVO does not retain the observer. A watcher owns it for the process lifetime.
static MonetaAppearanceObserver *observer;

@implementation MonetaAppearanceObserver
- (void)observeValueForKeyPath:(NSString *)keyPath ofObject:(id)object
                        change:(NSDictionary *)change context:(void *)context {
    // Let AppKit finish applying the appearance before resolving the wallpaper.
    dispatch_async(dispatch_get_main_queue(), ^{
        moneta_signal();
    });
}
@end

bool moneta_dark(void) {
    @autoreleasepool {
        bool effective = effectiveDark();
        if (!observer)
            return effective;
        // Changes can reach the defaults domain and AppKit in either order.
        // Prefer the effective appearance when both changed in the same turn.
        bool preferred = preferredDark();
        if (effective != observer.lastEffective)
            observer.dark = effective;
        else if (preferred != observer.lastPreference)
            observer.dark = preferred;
        observer.lastEffective = effective;
        observer.lastPreference = preferred;
        return observer.dark;
    }
}

// The settings process can replace the global domain without delivering an
// appearance notification. Only a change of the stored style counts, since
// unrelated writes can lag behind AppKit's temporary appearance overrides.
void moneta_read_preferences(const char *path) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        NSDictionary *settings = [NSDictionary dictionaryWithContentsOfURL:url error:nil];
        if (!settings)
            return;
        bool dark = [settings[@"AppleInterfaceStyle"] isEqual:@"Dark"];
        bool changed = observer.lastStored && observer.lastStored.boolValue != dark;
        if (changed || (!observer.lastStored && !NSScreen.screens.count))
            observer.dark = dark;
        observer.lastStored = @(dark);
    }
}

void moneta_observe_appearance(void) {
    if (observer)
        return;
    observer = [MonetaAppearanceObserver new];
    observer.lastPreference = preferredDark();
    observer.lastEffective = effectiveDark();
    observer.dark = observer.lastEffective;
    [backgroundApplication() addObserver:observer forKeyPath:@"effectiveAppearance" options:0 context:NULL];
    for (NSString *key in @[@"AppleInterfaceStyle", @"AppleInterfaceStyleSwitchesAutomatically"]) {
        [NSUserDefaults.standardUserDefaults addObserver:observer forKeyPath:key options:0 context:NULL];
    }
    [NSDistributedNotificationCenter.defaultCenter
        addObserverForName:@"AppleInterfaceThemeChangedNotification"
                    object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note) {
            (void)note;
            moneta_signal();
        }];
}
