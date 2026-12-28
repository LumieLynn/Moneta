#import <AppKit/AppKit.h>
#import <unistd.h>
#import "events.h"

static NSURL *existingFile(id value) {
    if ([value isKindOfClass:NSDictionary.class])
        value = value[@"relative"];
    if (![value isKindOfClass:NSString.class])
        return nil;
    NSString *text = value;
    NSURL *url = [text hasPrefix:@"/"] ? [NSURL fileURLWithPath:text] : [NSURL URLWithString:text];
    NSNumber *regular = nil;
    if (url.isFileURL && [url getResourceValue:&regular forKey:NSURLIsRegularFileKey error:nil] && regular.boolValue)
        return url;
    return nil;
}

static NSURL *originalURL(NSString *library, NSString *identifier) {
    NSString *relative = [@"originals" stringByAppendingPathComponent:[identifier substringToIndex:1].uppercaseString];
    NSString *folder = [library stringByAppendingPathComponent:relative];
    NSString *base = [folder stringByAppendingPathComponent:identifier];
    for (NSString *ext in @[@"jpeg", @"png", @"heic", @"jpg"]) {
        NSURL *url = existingFile([base stringByAppendingPathExtension:ext]);
        if (url)
            return url;
    }
    for (NSString *name in [NSFileManager.defaultManager contentsOfDirectoryAtPath:folder error:nil]) {
        if ([name.stringByDeletingPathExtension caseInsensitiveCompare:identifier] == NSOrderedSame)
            return existingFile([folder stringByAppendingPathComponent:name]);
    }
    return nil;
}

static NSURL *photoURL(NSString *identifier) {
    if (![identifier isKindOfClass:NSString.class] || ![[NSUUID alloc] initWithUUIDString:identifier])
        return nil;
    NSString *pictures = [NSHomeDirectory() stringByAppendingPathComponent:@"Pictures"];
    NSFileManager *manager = NSFileManager.defaultManager;
    for (NSString *library in [manager contentsOfDirectoryAtPath:pictures error:nil]) {
        if (![library hasSuffix:@".photoslibrary"])
            continue;
        NSURL *file = originalURL([pictures stringByAppendingPathComponent:library], identifier);
        if (file)
            return file;
    }
    return nil;
}

static NSURL *defaultDesktop(void) {
    // The default provider has no files or configuration payload. On recent
    // systems DefaultDesktop.heic points to an aerial with a paired JPEG still.
    NSString *path = [@"/System/Library/CoreServices/DefaultDesktop.heic" stringByResolvingSymlinksInPath];
    NSString *jpeg = [path.stringByDeletingPathExtension stringByAppendingPathExtension:@"jpg"];
    return existingFile(jpeg) ?: existingFile(path);
}

static NSDictionary *dictionary(id value) {
    return [value isKindOfClass:NSDictionary.class] ? value : nil;
}

static NSDictionary *propertyList(id data) {
    if (![data isKindOfClass:NSData.class] || ![data length])
        return nil;
    return dictionary([NSPropertyListSerialization propertyListWithData:data options:0 format:nil error:nil]);
}

// The store identifies the shuffle, while WallpaperAgent's view model lists
// the Photos assets explicitly added to the "Your Photos" collection.
static NSString *photoCatalogPath(void) {
    char buffer[PATH_MAX];
    size_t size = confstr(_CS_DARWIN_USER_CACHE_DIR, buffer, sizeof(buffer));
    NSString *cache = size && size <= sizeof(buffer) ? @(buffer) : nil;
    if (!cache)
        cache = [NSTemporaryDirectory().stringByDeletingLastPathComponent stringByAppendingPathComponent:@"C"];
    return [cache stringByAppendingPathComponent:
        @"com.apple.wallpaper.agent/com.apple.wallpaper.view-model-cache/"
        @"extension-com.apple.wallpaper.extension.image-desktop"];
}

char *moneta_photo_catalog(const char *path) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        NSDictionary *catalog = [NSDictionary dictionaryWithContentsOfURL:url error:nil];
        NSArray *groups = dictionary(catalog[@"viewModel"])[@"groups"];
        if (![groups isKindOfClass:NSArray.class])
            return NULL;
        NSMutableArray *photos = [NSMutableArray array];
        for (id group in groups) {
            id sortID = dictionary(dictionary(group)[@"sortID"])[@"id"];
            if (![sortID isEqual:@"com.apple.wallpaper.your-photos"])
                continue;
            NSArray *items = group[@"items"];
            if (![items isKindOfClass:NSArray.class])
                continue;
            for (id item in items) {
                NSDictionary *choice = dictionary(dictionary(item)[@"choice"]);
                NSDictionary *descriptor = dictionary(dictionary(choice[@"id"])[@"descriptor"]);
                if (![descriptor[@"provider"] isEqual:@"com.apple.wallpaper.extension.photos"])
                    continue;
                NSDictionary *config = propertyList(descriptor[@"configuration"]);
                NSString *identifier = config[@"identifier"];
                if (![config[@"type"] isEqual:@"asset"] || ![identifier isKindOfClass:NSString.class] ||
                    ![[NSUUID alloc] initWithUUIDString:identifier])
                    continue;
                NSDictionary *image = dictionary(dictionary(item[@"thumbnail"])[@"image"]);
                NSURL *preview = existingFile(image[@"url"]);
                NSString *library = preview.path;
                while (library.length > 1 && ![library.pathExtension isEqual:@"photoslibrary"])
                    library = library.stringByDeletingLastPathComponent;
                if (library.length <= 1)
                    continue;
                NSURL *original = originalURL(library, identifier);
                if (original && ![original.path isEqual:preview.path])
                    [photos addObject:@{@"original":original.path, @"preview":preview.path}];
            }
        }
        NSData *json = [NSJSONSerialization dataWithJSONObject:photos options:0 error:nil];
        return json.length ? strndup(json.bytes, json.length) : NULL;
    }
}

static BOOL wallpaperDark(NSDictionary *content) {
    NSDictionary *options = dictionary(propertyList(content[@"EncodedOptionValues"])[@"values"]);
    for (NSString *key in @[@"appearance", @"appearanceMode", @"style"]) {
        NSDictionary *picker = dictionary(dictionary(options[key])[@"picker"]);
        id value = dictionary(picker[@"_0"])[@"id"];
        if ([value isEqual:@"light"] || [value isEqual:@"dark"])
            return [value isEqual:@"dark"];
    }
    return moneta_dark();
}

static NSURL *desktopPreview(NSString *thumbnail, BOOL dark) {
    NSString *name = [thumbnail.stringByDeletingPathExtension
        stringByAppendingString:dark ? @" Dark" : @" Light"];
    NSURL *variant = existingFile([name stringByAppendingPathExtension:thumbnail.pathExtension]);
    return variant ?: existingFile(thumbnail);
}

// Some system wallpapers are rendered by an extension. Their choices contain
// neither a file nor a configuration payload, even on a fully downloaded Mac.
static NSURL *systemArtwork(NSString *provider, BOOL dark) {
    NSString *extensions = @"/System/Library/ExtensionKit/Extensions";
    if ([provider isEqual:@"com.apple.NeptuneOneExtension"]) {
        NSString *folder = [extensions stringByAppendingPathComponent:@"NeptuneOneWallpaper.appex/Contents/Resources"];
        return existingFile([folder stringByAppendingPathComponent:dark ? @"TahoeDark.heic" : @"TahoeLight.heic"])
            ?: existingFile([folder stringByAppendingPathComponent:@"thumbnail.heic"]);
    }
    if (![provider hasPrefix:@"com.apple.wallpaper.choice."] &&
        ![provider hasPrefix:@"com.apple.wallpaper.extension."])
        return nil;
    NSString *kind = [provider componentsSeparatedByString:@"."].lastObject;
    if ([kind isEqual:@"sequoia"]) {
        NSString *folder = [extensions stringByAppendingPathComponent:@"WallpaperSequoiaExtension.appex/Contents/Resources"];
        return existingFile([folder stringByAppendingPathComponent:dark ? @"thumbnail dark.heic" : @"thumbnail light.heic"])
            ?: existingFile([folder stringByAppendingPathComponent:@"thumbnail.heic"]);
    }
    if ([kind isEqual:@"macintosh"])
        return existingFile(@"/System/Library/Wallpapers/.thumbnails/Macintosh.heic");
    NSString *name = @{@"sonoma": @"Sonoma.heic", @"ventura": @"Ventura Graphic.heic",
                       @"monterey": @"Monterey Graphic.heic"}[kind];
    if (!name)
        return nil;
    NSString *folder = @"/System/Library/Desktop Pictures/.thumbnails";
    return desktopPreview([folder stringByAppendingPathComponent:name], dark);
}

static NSURL *desktopFile(NSURL *file, BOOL dark) {
    if (![file.pathExtension.lowercaseString isEqual:@"madesktop"])
        return file;
    NSDictionary *descriptor = [NSDictionary dictionaryWithContentsOfURL:file error:nil];
    NSString *thumbnail = descriptor[@"thumbnailPath"];
    if (![thumbnail isKindOfClass:NSString.class] || !thumbnail.isAbsolutePath)
        return nil;
    return [descriptor[@"isDynamic"] isEqual:@YES] ? desktopPreview(thumbnail, dark) : existingFile(thumbnail);
}

static NSURL *choiceURL(NSDictionary *choice, NSURL *workspace, BOOL dark, NSString **aerialID) {
    NSString *provider = choice[@"Provider"];
    if (![provider isKindOfClass:NSString.class])
        return workspace;
    if ([provider isEqual:@"default"])
        return defaultDesktop() ?: workspace;
    NSURL *artwork = systemArtwork(provider, dark);
    if (artwork)
        return artwork;
    BOOL aerial = [provider isEqual:@"com.apple.wallpaper.choice.aerials"] ||
                  [provider isEqual:@"com.apple.wallpaper.extension.aerials"];
    // The workspace URL can be a generic still or a movie for a dynamic
    // aerial. Its configured group is what identifies the active variant.
    if (workspace && !aerial)
        return workspace;
    NSArray *files = choice[@"Files"];
    if ([files isKindOfClass:NSArray.class] && files.count > 1)
        return workspace;
    NSURL *file = [files isKindOfClass:NSArray.class] ? existingFile(files.firstObject) : nil;
    if (file && !aerial)
        return file;
    NSDictionary *config = propertyList(choice[@"Configuration"]);
    NSString *identifier = config[@"identifier"];
    if (aerial) {
        NSString *asset = config[@"assetID"] ?: identifier;
        if ([asset isKindOfClass:NSString.class])
            *aerialID = [[NSUUID alloc] initWithUUIDString:asset].UUIDString;
        if (*aerialID)
            return nil;
    }
    for (NSString *key in @[@"url", @"URL", @"path", @"fileURL"]) {
        NSURL *url = existingFile(config[key]);
        if (url)
            return url;
    }
    if ([provider isEqual:@"com.apple.wallpaper.extension.photos"] &&
        (!config[@"type"] || [config[@"type"] isEqual:@"asset"]))
        return photoURL(identifier);
    return file ?: workspace;
}

static NSDictionary *configuredContent(NSDictionary *store, BOOL useDefault) {
    NSDictionary *displays = dictionary(store[@"Displays"]);
    NSDictionary *display = displays.count == 1 && NSScreen.screens.count <= 1 ? displays.allValues.firstObject : nil;
    NSDictionary *fallback = useDefault ? store[@"SystemDefault"] : nil;
    for (id candidate in @[display ?: @{}, store[@"AllSpacesAndDisplays"] ?: @{}, fallback ?: @{}]) {
        NSDictionary *setting = dictionary(candidate);
        for (NSString *channel in @[@"Desktop", @"Linked"]) {
            NSDictionary *content = dictionary(dictionary(setting[channel])[@"Content"]);
            if (!content)
                continue;
            // A playlist describes candidates, not which one is currently shown.
            id shuffle = content[@"Shuffle"];
            NSArray *choices = content[@"Choices"];
            if ((shuffle && ![shuffle isEqual:@"$null"] && ![shuffle isEqual:@NO]) ||
                ![choices isKindOfClass:NSArray.class] || choices.count != 1)
                return nil;
            return content;
        }
    }
    return nil;
}

typedef struct {
    bool aerial, portrait, dark, shuffle;
} WallpaperOptions;

char *moneta_wallpaper(const char *indexPath, WallpaperOptions *options) {
    @autoreleasepool {
        NSScreen *screen = NSScreen.screens.firstObject;
        NSURL *url = screen ? [NSWorkspace.sharedWorkspace desktopImageURLForScreen:screen] : nil;
        BOOL placeholder = [url.path isEqualToString:@"/System/Library/CoreServices/DefaultDesktop.heic"] ||
                           [url.path hasPrefix:@"/System/Library/Wallpapers/.default/"];
        NSURL *workspace = url.isFileURL && !placeholder ? existingFile(url.path) : nil;
        NSURL *index = [NSURL fileURLWithFileSystemRepresentation:indexPath isDirectory:NO relativeToURL:nil];
        NSDictionary *store = [NSDictionary dictionaryWithContentsOfURL:index error:nil];
        NSDictionary *content = configuredContent(store, !workspace);
        NSDictionary *choice = dictionary([content[@"Choices"] firstObject]);
        options->dark = wallpaperDark(content);
        if (!workspace && [choice[@"Provider"] isEqual:@"com.apple.wallpaper.extension.image"] &&
            [propertyList(choice[@"Configuration"])[@"type"] isEqual:@"userAddedPhotoShuffle"]) {
            options->shuffle = true;
            return strdup(photoCatalogPath().fileSystemRepresentation);
        }
        NSString *asset = nil;
        NSURL *file = choiceURL(choice, workspace, options->dark, &asset);
        if (asset) {
            options->aerial = true;
            options->portrait = screen && screen.frame.size.height > screen.frame.size.width;
            return strdup(asset.UTF8String);
        }
        if (!store && placeholder)
            file = defaultDesktop();
        file = desktopFile(file, options->dark);
        return file ? strdup(file.fileSystemRepresentation) : NULL;
    }
}
