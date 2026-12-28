#import <AppKit/AppKit.h>
#import <assert.h>
#import <unistd.h>
#import "events.h"

// Exercise the real main run loop in a separate process. The override applies
// only to this NSApplication and leaves the user's system settings alone.
static void expectTransition(NSAppearanceName name, bool dark) {
    alarm(5);
    NSApp.appearance = name ? [NSAppearance appearanceNamed:name] : nil;
    moneta_wait();
    alarm(0);
    assert(moneta_dark() == dark);
}

// Auto and Control Center can change the live defaults while AppKit keeps
// reporting the same appearance. NSArgumentDomain is local to this process.
static void expectPreference(bool dark, bool automatic) {
    alarm(5);
    NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
    NSString *style = dark ? @"Dark" : @"Light";
    [defaults setVolatileDomain:@{
        @"AppleInterfaceStyle": style,
        @"AppleInterfaceStyleSwitchesAutomatically": @(automatic)
    } forName:NSArgumentDomain];
    // Reading the replaced domain triggers its pending KVO notifications.
    NSString *current = [defaults stringForKey:@"AppleInterfaceStyle"];
    assert([current isEqualToString:style]);
    moneta_wait();
    alarm(0);
    assert(moneta_dark() == dark);
}

int main(void) {
    @autoreleasepool {
        moneta_subscribe(false);
        bool initial = moneta_dark();
        NSAppearanceName opposite = initial ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua;
        expectTransition(opposite, !initial);
        expectTransition(nil, initial);
        expectTransition(opposite, !initial);
        expectTransition(initial ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua, initial);

        // Keep the app's explicit override pinned for the entire sequence.
        expectPreference(!initial, false);
        expectPreference(initial, true);
        expectPreference(!initial, true);
        expectPreference(initial, true);
    }
}
