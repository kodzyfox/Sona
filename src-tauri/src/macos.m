#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <AVFoundation/AVFoundation.h>
#import <ApplicationServices/ApplicationServices.h>

bool sona_dock_visible(void) {
    @autoreleasepool {
        return NSRunningApplication.currentApplication.activationPolicy == NSApplicationActivationPolicyRegular;
    }
}

// Read-only diagnostic. No capture session or permission prompt.
int sona_microphone_status(void) {
    @autoreleasepool {
        return (int)[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    }
}

// Called on the engine thread. Never block the application event loop.
bool sona_microphone(void) {
    @autoreleasepool {
        AVAuthorizationStatus status = sona_microphone_status();
        if (status != AVAuthorizationStatusNotDetermined) return status == AVAuthorizationStatusAuthorized;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block BOOL allowed = NO;
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL granted) {
            allowed = granted;
            dispatch_semaphore_signal(done);
        }];
        return !dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 90 * NSEC_PER_SEC)) && allowed;
    }
}
bool sona_source(char *out, size_t cap) {
    @autoreleasepool {
        NSString *name = [NSWorkspace.sharedWorkspace.frontmostApplication valueForKey:@"localizedName"];
        return [name getCString:out maxLength:cap encoding:NSUTF8StringEncoding];
    }
}

int sona_target(void) {
    @autoreleasepool {
        return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    }
}
bool sona_access(void) { return AXIsProcessTrusted(); }

// Look up the 27.3 constants at runtime so older build SDKs can still
// produce a binary that supports scoped grants on a newer Mac.
#import <dlfcn.h>
static NSString *axConstant(const char *name) {
    CFStringRef const *symbol = dlsym(RTLD_DEFAULT, name);
    return symbol ? (__bridge NSString *)*symbol : nil;
}
static NSString *targetKey(void) {
    return axConstant("kAXTrustedCheckOptionTargetBundleIdentifier");
}
static NSString *allTarget(void) {
    return axConstant("kAXTrustedCheckTargetAllApplications");
}
bool sona_scoped(void) { return targetKey() && allTarget(); }
static bool checkAX(NSString *bundle, BOOL prompt) {
    NSMutableDictionary *options = [NSMutableDictionary dictionary];
    if (bundle) options[targetKey()] = bundle;
    if (prompt) options[(__bridge NSString *)kAXTrustedCheckOptionPrompt] = @YES;
    return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
}
bool sona_full_access(void) {
    @autoreleasepool {
        return sona_scoped() ? checkAX(allTarget(), NO) : sona_access();
    }
}
bool sona_target_access(int pid) {
    @autoreleasepool {
        if (!sona_scoped()) return sona_access();
        NSString *bundle = [NSRunningApplication runningApplicationWithProcessIdentifier:pid].bundleIdentifier;
        return bundle.length ? checkAX(bundle, NO) : sona_full_access();
    }
}

// Query a fixed set of editors on explicit diagnostic requests only.
int sona_editor_status(const char *identifier) {
    @autoreleasepool {
        NSString *bundle = [NSString stringWithUTF8String:identifier];
        if (![NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:bundle]) return -1;
        return sona_scoped() ? checkAX(bundle, NO) : sona_access();
    }
}

// Only called from explicit user actions. Prompt delivery is asynchronous.
int sona_request_access(bool all, bool english) {
    @autoreleasepool {
        if (![NSThread isMainThread]) {
            __block int result;
            dispatch_sync(dispatch_get_main_queue(), ^{ result = sona_request_access(all, english); });
            return result;
        }
        if (all) return checkAX(sona_scoped() ? allTarget() : nil, YES);
        if (!sona_scoped()) return -1;
        NSOpenPanel *panel = [NSOpenPanel openPanel];
        panel.directoryURL = [NSURL fileURLWithPath:@"/Applications"];
        panel.message = english ? @"Choose an app where Sona can insert text." : @"Выбери приложение, куда Sona будет вставлять текст.";
        panel.prompt = english ? @"Choose" : @"Выбрать";
        panel.canChooseDirectories = NO;
        panel.canChooseFiles = YES;
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        panel.allowedFileTypes = @[@"app"];
#pragma clang diagnostic pop
        if ([panel runModal] != NSModalResponseOK) return 2;
        NSString *bundle = [NSBundle bundleWithURL:panel.URL].bundleIdentifier;
        if (!bundle.length || [bundle isEqual:NSBundle.mainBundle.bundleIdentifier] ||
            [bundle isEqual:allTarget()]) return -2;
        return checkAX(bundle, YES);
    }
}

// The recording HUD must not become the key window in place of the editor.
void sona_show_overlay(void *window) {
    NSWindow *hud = (__bridge NSWindow *)window;
    [hud orderFrontRegardless];
}

// Copy only the identity and metadata of the focused control. Never read its
// value, the contents of a document or selected text.
static id attribute(AXUIElementRef element, CFStringRef name) {
    CFTypeRef value = NULL;
    if (AXUIElementCopyAttributeValue(element, name, &value) != kAXErrorSuccess) return nil;
    return CFBridgingRelease(value);
}

static bool isElement(id value) {
    return value && CFGetTypeID((__bridge CFTypeRef)value) == AXUIElementGetTypeID();
}

static NSArray *menuChildren(AXUIElementRef element) {
    id children = attribute(element, kAXChildrenAttribute);
    return [children isKindOfClass:NSArray.class] ? children : nil;
}

static bool chromiumBrowser(NSString *bundle) {
    return [bundle isEqual:@"com.brave.Browser"] || [bundle isEqual:@"com.google.Chrome"] ||
           [bundle isEqual:@"com.microsoft.edgemac"] || [bundle isEqual:@"org.chromium.Chromium"] ||
           [bundle isEqual:@"company.thebrowser.Browser"];
}

static bool webEditor(NSString *bundle) {
    return chromiumBrowser(bundle) || (bundle && [@[
        @"com.apple.Safari", @"org.mozilla.firefox", @"com.microsoft.VSCode",
        @"com.microsoft.VSCodeInsiders", @"com.google.antigravity-ide", @"com.hnc.Discord",
        @"dev.vencord.vesktop", @"com.tinyspeck.slackmacgap", @"notion.id", @"com.microsoft.teams2"
    ] containsObject:bundle]);
}

static bool testBrowser(int pid) {
    NSString *bundle = [NSRunningApplication runningApplicationWithProcessIdentifier:pid].bundleIdentifier;
    return [bundle isEqual:@"com.brave.Browser"] || [bundle isEqual:@"com.google.Chrome"] ||
        [bundle isEqual:@"com.apple.Safari"];
}

// Integration test only. Restrict clipboard writes to the dedicated test
// window in the supplied browser process. Do not return or log window titles.
bool sona_brave_test_window(int pid, const char *token) {
    @autoreleasepool {
        if (pid <= 0 || !token || pid != sona_target() || !testBrowser(pid) || !sona_target_access(pid))
            return false;
        AXUIElementRef app = AXUIElementCreateApplication(pid);
        if (!app) return false;
        AXUIElementSetMessagingTimeout(app, 0.4f);
        id window = attribute(app, kAXFocusedWindowAttribute);
        CFRelease(app);
        if (!isElement(window)) return false;
        NSString *title = attribute((__bridge AXUIElementRef)window, kAXTitleAttribute);
        NSString *prefix = [NSString stringWithFormat:@"Sona Paste Test %s", token];
        return [title isKindOfClass:NSString.class] && [title hasPrefix:prefix] && pid == sona_target();
    }
}

static id readFocus(AXUIElementRef app, AXError *status) {
    CFTypeRef value = NULL;
    *status = AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute, &value);
    if (*status != kAXErrorSuccess || !value) return nil;
    id result = CFBridgingRelease(value);
    return CFGetTypeID(value) == AXUIElementGetTypeID() ? result : nil;
}

// A newly started Brave may take a couple of seconds to publish its AX tree.
// Let audio start immediately. Bind to the first focused field in the original
// window, then use the same identity checks as for an already active editor.
@interface SonaPendingField : NSObject
@property(nonatomic, strong) dispatch_group_t ready;
@property(nonatomic, strong) id field;
@end
@implementation SonaPendingField
@end

static id pendingWebField(int pid, id window) {
    SonaPendingField *pending = [SonaPendingField new];
    pending.ready = dispatch_group_create();
    __weak SonaPendingField *weakPending = pending;
    dispatch_group_async(pending.ready, dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        @autoreleasepool {
            AXUIElementRef app = AXUIElementCreateApplication(pid);
            if (!app) return;
            AXUIElementSetMessagingTimeout(app, 0.1f);
            NSTimeInterval deadline = NSProcessInfo.processInfo.systemUptime + 2.6;
            while (weakPending && NSProcessInfo.processInfo.systemUptime < deadline) {
                [NSThread sleepForTimeInterval:0.08];
                if (!weakPending || pid != sona_target() ||
                    ![window isEqual:attribute(app, kAXFocusedWindowAttribute)]) break;
                AXError error;
                id field = readFocus(app, &error);
                if (field) {
                    if (pid == sona_target() && [window isEqual:attribute(app, kAXFocusedWindowAttribute)])
                        weakPending.field = field;
                    break;
                }
                if (error != kAXErrorNoValue && error != kAXErrorCannotComplete) break;
            }
            CFRelease(app);
        }
    });
    return pending;
}

static id findField(int pid, bool starting, AXError *status) {
    *status = kAXErrorInvalidUIElement;
    if (pid <= 0 || pid != sona_target()) return nil;
    if (!sona_target_access(pid)) {
        *status = kAXErrorAPIDisabled;
        return nil;
    }
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app) return nil;
    AXUIElementSetMessagingTimeout(app, 0.15f);
    id field = readFocus(app, status);
    if (!field && *status != kAXErrorAPIDisabled && pid == sona_target()) {
        // Chromium can defer exposing web controls until an accessibility client
        // explicitly asks. Never request this on an unrelated application.
        bool warm = starting && webEditor([NSRunningApplication runningApplicationWithProcessIdentifier:pid].bundleIdentifier);
        if (warm) {
            AXUIElementSetAttributeValue(app, CFSTR("AXEnhancedUserInterface"), kCFBooleanTrue);
        }
        id window = attribute(app, kAXFocusedWindowAttribute);
        if (!isElement(window)) window = nil;
        if (window) field = readFocus((__bridge AXUIElementRef)window, status);
        if (!field && pid == sona_target()) field = readFocus(app, status);
        if (!field && warm && window && pid == sona_target() &&
            (*status == kAXErrorNoValue || *status == kAXErrorCannotComplete)) {
            field = pendingWebField(pid, window);
        }
    }
    CFRelease(app);
    if (!field && *status != kAXErrorAPIDisabled && pid == sona_target() && sona_full_access()) {
        AXUIElementRef system = AXUIElementCreateSystemWide();
        if (system) {
            AXUIElementSetMessagingTimeout(system, 0.15f);
            field = readFocus(system, status);
            CFRelease(system);
            pid_t owner = 0;
            if (field && (AXUIElementGetPid((__bridge AXUIElementRef)field, &owner) != kAXErrorSuccess || owner != pid))
                return nil;
        }
    }
    return pid == sona_target() ? field : nil;
}

static id focusedField(int pid) {
    AXError status;
    return findField(pid, false, &status);
}

void *sona_capture_field(int pid, int *failure) {
    @autoreleasepool {
        AXError status;
        id field = findField(pid, true, &status);
        *failure = (int)status;
        return (__bridge_retained void *)field;
    }
}
void sona_release_field(void *field) {
    if (field) CFRelease(field);
}

// Shared with platform.rs. Never use a second insertion method after a
// timeout: the editor may have handled the first request already.
enum FieldResult { Inserted, UsePaste, FocusChanged, NotEditable, Unconfirmed, NoField, ProtectedField, NotEditor, AccessDenied, MenuOnly };
static enum FieldResult insertInField(int pid, void *saved, NSString *text) {
    if (!saved) return NoField;
    if ([(__bridge id)saved isKindOfClass:SonaPendingField.class]) {
        SonaPendingField *pending = (__bridge SonaPendingField *)saved;
        if (dispatch_group_wait(pending.ready, dispatch_time(DISPATCH_TIME_NOW, 3 * NSEC_PER_SEC)) ||
            !pending.field) return NoField;
        saved = (__bridge void *)pending.field;
    }
    id current = focusedField(pid);
    if (!current || !CFEqual(saved, (__bridge CFTypeRef)current)) return FocusChanged;
    AXUIElementRef field = (__bridge AXUIElementRef)current;
    AXUIElementSetMessagingTimeout(field, 0.18f);
    NSString *role = attribute(field, kAXRoleAttribute);
    NSString *subrole = attribute(field, kAXSubroleAttribute);
    if ([subrole isEqual:(__bridge NSString *)kAXSecureTextFieldSubrole] ||
        [attribute(field, CFSTR("AXProtectedContent")) isEqual:@YES]) return ProtectedField;
    if (![role isKindOfClass:NSString.class] ||
        [attribute(field, kAXEnabledAttribute) isEqual:@NO]) return NotEditable;

    if ([role isEqual:(__bridge NSString *)kAXButtonRole] ||
        [role isEqual:(__bridge NSString *)kAXStaticTextRole] ||
        [role isEqual:@"AXLink"]) return NotEditor;
    Boolean writable = false;
    AXError check = AXUIElementIsAttributeSettable(field, kAXSelectedTextAttribute, &writable);
    if (check == kAXErrorAPIDisabled) return AccessDenied;
    if (check == kAXErrorInvalidUIElement) return FocusChanged;
    if (check != kAXErrorSuccess) writable = false;
    // Some web editors expose only a selection range and accept ordinary paste.
    BOOL editor = writable || [role isEqual:(__bridge NSString *)kAXTextFieldRole] ||
        [role isEqual:(__bridge NSString *)kAXTextAreaRole] ||
        [role isEqual:(__bridge NSString *)kAXComboBoxRole] ||
        [attribute(field, CFSTR("AXEditable")) isEqual:@YES] ||
        attribute(field, kAXInsertionPointLineNumberAttribute) != nil ||
        attribute(field, kAXSelectedTextRangeAttribute) != nil;
    if (!editor) {
        // Chromium/Electron contenteditable can expose just a group or web area.
        if (!([role isEqual:@"AXGroup"] || [role isEqual:@"AXWebArea"] ||
              [role isEqual:@"AXUnknown"] || [role isEqual:@"AXScrollArea"])) return NotEditor;
        return MenuOnly;
    }
    id last = focusedField(pid);
    if (!last || !CFEqual(saved, (__bridge CFTypeRef)last)) return FocusChanged;
    // Web editors can acknowledge AXSelectedText without editing the DOM. Route
    // through the browser's Paste command so JS editors receive a paste event.
    if (!text || !writable || webEditor([NSRunningApplication runningApplicationWithProcessIdentifier:pid].bundleIdentifier)) return UsePaste;

    AXError result = AXUIElementSetAttributeValue(field, kAXSelectedTextAttribute, (__bridge CFStringRef)text);
    if (result == kAXErrorSuccess) return Inserted;
    if (result == kAXErrorAttributeUnsupported || result == kAXErrorNotImplemented ||
        result == kAXErrorIllegalArgument) return UsePaste;
    return Unconfirmed;
}

int sona_insert(int pid, void *field, const uint8_t *bytes, size_t length) {
    @autoreleasepool {
        NSString *text = [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
        return text.length ? insertInField(pid, field, text) : NotEditable;
    }
}

// Some apps expose Paste through their Edit menu but don't implement writable
// AXSelectedText. Look only at the Edit menu, never document or history menus.
static id pasteCommand(int pid) {
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app) return nil;
    AXUIElementSetMessagingTimeout(app, 0.15f);
    id bar = attribute(app, kAXMenuBarAttribute);
    CFRelease(app);
    if (!isElement(bar)) return nil;
    for (id heading in menuChildren((__bridge AXUIElementRef)bar)) {
        if (!isElement(heading)) continue;
        AXUIElementRef h = (__bridge AXUIElementRef)heading;
        NSString *name = attribute(h, kAXTitleAttribute);
        if (!name || ![@[@"Edit", @"Правка", @"Редактирование", @"Bearbeiten", @"Édition",
                       @"Edición", @"Редагування"] containsObject:name]) continue;
        id menu = menuChildren(h).firstObject;
        if (!isElement(menu)) return nil;
        for (id item in menuChildren((__bridge AXUIElementRef)menu)) {
            if (!isElement(item)) continue;
            AXUIElementRef entry = (__bridge AXUIElementRef)item;
            NSString *title = attribute(entry, kAXTitleAttribute);
            if (!title || ![@[@"Paste", @"Вставить", @"Einsetzen", @"Coller", @"Pegar",
                            @"Вставити"] containsObject:title]) continue;
            // Safari exposes a stable identifier even when no Cmd+V metadata
            // is published. Do not select ForcePaste or PasteAndMatchStyle.
            if (![attribute(entry, kAXIdentifierAttribute) isEqual:@"Paste"]) {
                NSString *key = attribute(entry, kAXMenuItemCmdCharAttribute);
                if (![key isKindOfClass:NSString.class]) key = nil;
                if (![[key uppercaseString] isEqual:@"V"] && ![[key uppercaseString] isEqual:@"М"] &&
                    ![attribute(entry, kAXMenuItemCmdVirtualKeyAttribute) isEqual:@(kVK_ANSI_V)]) continue;
                if (![attribute(entry, kAXMenuItemCmdModifiersAttribute) isEqual:@0]) continue;
            }
            if ([attribute(entry, kAXEnabledAttribute) isEqual:@YES]) return item;
        }
    }
    return nil;
}

bool sona_paste(int pid, void *field, NSInteger revision) {
    @autoreleasepool {
        if (revision != NSPasteboard.generalPasteboard.changeCount) return false;
        // With hold-to-talk, Ctrl/Shift may still be down when Space is released.
        const CGEventFlags modifiers = kCGEventFlagMaskControl | kCGEventFlagMaskShift |
            kCGEventFlagMaskAlternate | kCGEventFlagMaskCommand | kCGEventFlagMaskSecondaryFn;
        for (int i = 0; i < 40; ++i) {
            if (!(CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers)) break;
            [NSThread sleepForTimeInterval:0.015];
        }
        if (CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers) return false;
        enum FieldResult route = insertInField(pid, field, nil);
        if (route != UsePaste && route != MenuOnly) return false;
        id paste = pasteCommand(pid);
        if (insertInField(pid, field, nil) != route || pid != sona_target() ||
            (CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers) ||
            revision != NSPasteboard.generalPasteboard.changeCount) return false;
        if (paste) {
            AXError result = AXUIElementPerformAction((__bridge AXUIElementRef)paste, kAXPressAction);
            if (result == kAXErrorSuccess) return true;
            if (result != kAXErrorActionUnsupported && result != kAXErrorNotImplemented) return false;
        }
        // An unsupported menu action may return after focus has moved within the app.
        if (route == MenuOnly || !CGPreflightPostEventAccess() ||
            (paste && insertInField(pid, field, nil) != UsePaste)) return false;
        CGEventRef down = CGEventCreateKeyboardEvent(NULL, kVK_ANSI_V, true);
        CGEventRef up = CGEventCreateKeyboardEvent(NULL, kVK_ANSI_V, false);
        bool sent = down && up && pid == sona_target() &&
            !(CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers) &&
            revision == NSPasteboard.generalPasteboard.changeCount;
        if (sent) {
            CGEventSetFlags(down, kCGEventFlagMaskCommand);
            CGEventSetFlags(up, kCGEventFlagMaskCommand);
            CGEventPostToPid(pid, down);
            CGEventPostToPid(pid, up);
        }
        if (down) CFRelease(down);
        if (up) CFRelease(up);
        return sent;
    }
}

// Observe modifier changes only while Fn is the user's chosen shortcut.
// The Function flag alone is also set for navigation keys. Filter by physical
// key code and never consume the event or inspect typed characters.
typedef void (*SonaFnHandler)(bool);
static id fnLocal, fnGlobal;
static NSUInteger fnGeneration;
static BOOL fnDown, fnRecording;
static NSTimeInterval lastTap;
static void handleFn(NSEvent *event, SonaFnHandler changed) {
    if (event.keyCode != kVK_Function) {
        // A modifier added during the hold delay turns Fn into a chord.
        if (fnDown && !fnRecording) ++fnGeneration;
        return;
    }
    BOOL pressed = (event.modifierFlags & NSEventModifierFlagFunction) != 0;
    if (pressed == fnDown) return;
    fnDown = pressed;
    NSUInteger generation = ++fnGeneration;
    if (!pressed) {
        lastTap = fnRecording ? 0 : NSProcessInfo.processInfo.systemUptime;
        if (fnRecording) changed(false);
        fnRecording = NO;
        return;
    }
    // Leave double-Fn to system dictation and ignore modifier chords.
    if ((lastTap && NSProcessInfo.processInfo.systemUptime - lastTap < 0.4) ||
        (event.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagControl |
                                NSEventModifierFlagOption | NSEventModifierFlagShift))) return;
    // Ignore short taps used to switch keyboard language.
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 180 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
        if (generation == fnGeneration && fnDown) {
            fnRecording = YES;
            changed(true);
        }
    });
}
bool sona_fn_monitor(bool enabled, SonaFnHandler changed) {
    if (![NSThread isMainThread]) {
        __block bool result = false;
        dispatch_sync(dispatch_get_main_queue(), ^{ result = sona_fn_monitor(enabled, changed); });
        return result;
    }
    if (fnLocal) [NSEvent removeMonitor:fnLocal];
    if (fnGlobal) [NSEvent removeMonitor:fnGlobal];
    fnLocal = fnGlobal = nil;
    ++fnGeneration;
    fnDown = fnRecording = NO;
    lastTap = 0;
    if (!enabled) return true;
    fnGlobal = [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskFlagsChanged handler:^(NSEvent *event) {
        handleFn(event, changed);
    }];
    fnLocal = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskFlagsChanged handler:^NSEvent *(NSEvent *event) {
        handleFn(event, changed);
        return event;
    }];
    if (!fnGlobal || !fnLocal) {
        sona_fn_monitor(false, changed);
        return false;
    }
    return true;
}
