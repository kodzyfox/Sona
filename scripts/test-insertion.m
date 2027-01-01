// Exercise the macOS routing code against synthetic controls only. Never read
// a real selection, change the general pasteboard, or post keyboard events.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <AVFoundation/AVFoundation.h>
#import <Carbon/Carbon.h>
#include <assert.h>

static NSInteger revision;
static BOOL changeClipboard;
static unsigned posts, presses;
static BOOL menuEnabled, cold, denied, delayed;
static unsigned activation, reads;
static NSString *bundleID = @"com.brave.Browser";
@interface TestApplication : NSObject
@end
@implementation TestApplication
+ (TestApplication *)currentApplication { return [TestApplication new]; }
- (NSApplicationActivationPolicy)activationPolicy { return NSApplicationActivationPolicyRegular; }
+ (TestApplication *)runningApplicationWithProcessIdentifier:(int)pid {return [TestApplication new];}
- (NSString *)bundleIdentifier { return bundleID; }
@end
static AXError checkResult = kAXErrorSuccess;
static AXError pressResult = kAXErrorSuccess;
@interface TestBoard : NSObject
@end
@implementation TestBoard
+ (TestBoard *)generalPasteboard { return [TestBoard new]; }
- (NSInteger)changeCount { return changeClipboard ? ++revision : revision; }
@end
static int front = 123;
static BOOL trusted = YES, enabled = YES, secure, testWritable = YES;
static AXError writeResult = kAXErrorSuccess;
static NSString *written;
static unsigned writes;
static AXUIElementRef focused, bar, edit, menu, pasteItem;
static CFStringRef commandID;
static BOOL malformed, badKey, changeAfterPress;
static CFStringRef editName = CFSTR("Правка"), pasteName = CFSTR("Вставить");
static CFStringRef role;

@interface TestWorkspace : NSObject
@end
@implementation TestWorkspace
- (NSURL *)URLForApplicationWithBundleIdentifier:(NSString *)bundle {return nil;}
+ (TestWorkspace *)sharedWorkspace { return [TestWorkspace new]; }
- (TestWorkspace *)frontmostApplication { return self; }
- (int)processIdentifier { return front; }
@end
static AXError readAttribute(AXUIElementRef element, CFStringRef attr, CFTypeRef *value) {
    if (CFEqual(attr, kAXFocusedUIElementAttribute)) {
        if (denied) return kAXErrorAPIDisabled;
        *value = cold || (delayed && ++reads < 5) ? NULL : focused; cold = NO;
    }
    else if (CFEqual(attr, kAXFocusedWindowAttribute)) *value = delayed ? focused : NULL;
    else if (CFEqual(attr, kAXMenuBarAttribute)) *value = menuEnabled ? bar : NULL;
    else if (CFEqual(attr, kAXChildrenAttribute)) {
        AXUIElementRef child = element == bar ? edit : element == edit ? menu : pasteItem;
        *value = CFBridgingRetain(malformed ? (id)@7 : @[(__bridge id)child]); return kAXErrorSuccess;
    }
    else if (CFEqual(attr, kAXTitleAttribute)) *value = element == edit ? editName : pasteName;
    else if (CFEqual(attr, kAXIdentifierAttribute)) *value = commandID;
    else if (CFEqual(attr, kAXMenuItemCmdCharAttribute)) *value = badKey ? (CFTypeRef)kCFBooleanTrue : CFSTR("V");
    else if (CFEqual(attr, kAXMenuItemCmdVirtualKeyAttribute)) *value = NULL;
    else if (CFEqual(attr, kAXMenuItemCmdModifiersAttribute)) *value = (__bridge CFTypeRef)@0;
    else if (CFEqual(attr, CFSTR("AXProtectedContent")) || CFEqual(attr, CFSTR("AXEditable")) ||
             CFEqual(attr, kAXInsertionPointLineNumberAttribute)) *value = NULL;
    else if (CFEqual(attr, kAXRoleAttribute)) *value = role;
    else if (CFEqual(attr, kAXSubroleAttribute)) *value = secure ? kAXSecureTextFieldSubrole : NULL;
    else if (CFEqual(attr, kAXEnabledAttribute)) *value = enabled ? kCFBooleanTrue : kCFBooleanFalse;
    else if (CFEqual(attr, kAXSelectedTextRangeAttribute)) *value = NULL;
    else { assert(!"Unexpected read"); }
    if (!*value) return kAXErrorNoValue;
    CFRetain(*value);
    return kAXErrorSuccess;
}
static AXError writeAttribute(AXUIElementRef element, CFStringRef attr, CFTypeRef value) {
    if (CFEqual(attr,CFSTR("AXEnhancedUserInterface"))) {
        ++activation; return kAXErrorSuccess;
    }
    assert(element == focused && CFEqual(attr, kAXSelectedTextAttribute));
    written = [(__bridge NSString *)value copy];
    ++writes;
    return writeResult;
}
#define NSRunningApplication TestApplication
#define NSWorkspace TestWorkspace
#define NSPasteboard TestBoard
#define AXIsProcessTrusted() trusted
#define AXIsProcessTrustedWithOptions(opts) trusted
#define CGPreflightPostEventAccess() true
#define AXUIElementPerformAction(el,action) (++presses, focused = changeAfterPress ? bar : focused, pressResult)
#define AXUIElementCreateApplication(pid) AXUIElementCreateSystemWide()
#define AXUIElementSetMessagingTimeout(element, timeout) ((void)0)
#define AXUIElementCopyAttributeValue readAttribute
#define AXUIElementIsAttributeSettable(el, name, out) (*(out) = testWritable, checkResult)
#define AXUIElementSetAttributeValue writeAttribute
#define CGEventSourceFlagsState(source) 0
#define CGEventCreateKeyboardEvent(src,key,down) ((CGEventRef)CFRetain(kCFBooleanTrue))
#define CGEventSetFlags(event,flags) assert((flags) == kCGEventFlagMaskCommand)
#define CGEventPostToPid(pid,event) (++posts)
#import "../src-tauri/src/macos.m"

#undef AXUIElementCreateApplication
int main(void) {
    @autoreleasepool {
        role = kAXTextAreaRole;
        focused = AXUIElementCreateSystemWide();
        bar = AXUIElementCreateApplication(getpid());
        edit = AXUIElementCreateApplication(getpid());
        menu = AXUIElementCreateApplication(getpid());
        pasteItem = AXUIElementCreateApplication(getpid());
        int failure = 0;
        trusted = NO;
        assert(!sona_capture_field(123, &failure));
        trusted = YES;
        denied = YES;
        assert(!sona_capture_field(123, &failure) && failure == kAXErrorAPIDisabled && activation == 0);
        denied = NO;
        delayed = YES;
        void *warm = sona_capture_field(123, &failure);
        assert(warm && activation == 1);
        assert(insertInField(123,warm,@"Brave") == UsePaste && reads >= 5);
        assert(writes == 0);
        sona_release_field(warm);
        delayed = NO;
        cold = YES;
        void *saved = sona_capture_field(123, &failure);
        assert(saved);
        const char *text = "Привет, мир! 🌍\n第二行";
        #define ATTEMPT() sona_insert(123, saved, (const uint8_t *)text, strlen(text))
        // Even when AXSelectedText claims to be writable, Brave must use Paste.
        assert(ATTEMPT() == UsePaste && writes == 0);
        menuEnabled = YES;
        assert(sona_paste(123,saved,revision) && presses == 1 && posts == 0);
        presses = 0;
        menuEnabled = NO;
        for (NSString *bundle in @[@"com.google.Chrome", @"com.apple.Safari", @"com.hnc.Discord", @"com.microsoft.VSCode",
            @"com.microsoft.edgemac", @"org.chromium.Chromium", @"company.thebrowser.Browser",
            @"org.mozilla.firefox", @"com.microsoft.VSCodeInsiders", @"com.google.antigravity-ide",
            @"dev.vencord.vesktop", @"com.tinyspeck.slackmacgap", @"notion.id", @"com.microsoft.teams2"]) {
            bundleID = bundle;
            assert(ATTEMPT() == UsePaste && writes == 0);
            menuEnabled = YES;
            assert(sona_paste(123,saved,revision) && presses == 1);
            menuEnabled = NO;
            presses = 0;
        }
        for (NSString *bundle in @[@"com.microsoft.Word", @"ru.keepcoder.Telegram", @"com.tdesktop.Telegram",
            @"org.telegram.desktop", @"com.apple.MobileSMS", @"com.apple.mail", @"com.apple.Notes",
            @"com.apple.iWork.Pages", @"com.apple.TextEdit"]) {
            bundleID = bundle;
            written = nil;
            writes = 0;
            assert(ATTEMPT() == Inserted && writes == 1);
            assert([written isEqualToString:[NSString stringWithUTF8String:text]]);
        }
        front = 456;
        assert(ATTEMPT() == FocusChanged);
        front = 123;
        AXUIElementRef old = focused;
        focused = AXUIElementCreateApplication(getpid());
        assert(ATTEMPT() == FocusChanged);
        CFRelease(focused);
        focused = old;
        secure = YES;
        assert(ATTEMPT() == ProtectedField);
        secure = NO;
        enabled = NO;
        assert(ATTEMPT() == NotEditable);
        enabled = YES;
        testWritable = NO;
        assert(ATTEMPT() == UsePaste);
        changeClipboard = YES;
        assert(!sona_paste(123,saved,revision) && posts == 0);
        changeClipboard = NO;
        assert(sona_paste(123,saved,revision) && posts == 2);
        role = kAXButtonRole;
        assert(ATTEMPT() == NotEditor);
        role = kAXGroupRole;
        assert(ATTEMPT() == MenuOnly);
        assert(!sona_paste(123,saved,revision) && posts == 2);
        menuEnabled = YES;
        assert(sona_paste(123,saved,revision) && presses == 1 && posts == 2);
        role = kAXTextAreaRole;
        checkResult = kAXErrorNotImplemented;
        assert(ATTEMPT() == UsePaste);
        pressResult = kAXErrorCannotComplete;
        assert(!sona_paste(123,saved,revision) && presses == 2 && posts == 2);
        checkResult = kAXErrorAPIDisabled;
        assert(ATTEMPT() == AccessDenied);
        checkResult = kAXErrorSuccess;
        assert(writes == 1);
        role = kAXTextFieldRole;
        testWritable = YES;
        writeResult = kAXErrorCannotComplete;
        assert(ATTEMPT() == Unconfirmed && writes == 2);
        role = kAXButtonRole;
        assert(ATTEMPT() == NotEditor && writes == 2);
        role = kAXTextAreaRole;
        editName = CFSTR("Édition"); pasteName = CFSTR("Coller");
        assert(pasteCommand(123));
        malformed = YES;
        assert(!pasteCommand(123));
        malformed = NO;
        badKey = YES;
        assert(!pasteCommand(123));
        commandID = CFSTR("ForcePaste");
        assert(!pasteCommand(123));
        commandID = CFSTR("Paste");
        assert(pasteCommand(123));
        commandID = NULL;
        badKey = NO;
        changeAfterPress = YES;
        pressResult = kAXErrorActionUnsupported;
        assert(!sona_paste(123, saved, revision) && posts == 2);
        sona_release_field(saved);
        CFRelease(old);
        CFRelease(bar); CFRelease(edit); CFRelease(menu); CFRelease(pasteItem);
        puts("macOS: direct input, focus, permission, secure field, fallback and timeout passed");
    }
}
