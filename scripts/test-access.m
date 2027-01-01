// Exercise the native request dictionaries without displaying a permission prompt.
#import <ApplicationServices/ApplicationServices.h>
#include <assert.h>
static NSDictionary *lastOptions;
static Boolean checkOptions(CFDictionaryRef options) {
    lastOptions = [(__bridge NSDictionary *)options copy];
    return false;
}
#define AXIsProcessTrustedWithOptions checkOptions
#import "../src-tauri/src/macos.m"
#undef AXIsProcessTrustedWithOptions

int main(void) {
    @autoreleasepool {
        NSString *prompt = (__bridge NSString *)kAXTrustedCheckOptionPrompt;
        if (sona_scoped()) {
            assert(!sona_full_access());
            assert(!lastOptions[prompt]);
            assert([lastOptions[targetKey()] isEqual:allTarget()]);
            assert(!checkAX(@"org.example.Editor", YES));
            assert([lastOptions[targetKey()] isEqual:@"org.example.Editor"]);
            assert([lastOptions[prompt] boolValue]);
            assert(!checkAX(@"org.example.Editor", NO));
            assert(!lastOptions[prompt]);
        }
        assert(sona_request_access(true, true) == 0);
        assert([lastOptions[prompt] boolValue]);
        if (sona_scoped()) assert([lastOptions[targetKey()] isEqual:allTarget()]);
        else assert(lastOptions.count == 1);
        puts("AX options passed");
    }
}
