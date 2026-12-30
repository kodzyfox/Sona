#import "../src-tauri/src/macos.m"
#include <assert.h>
static int presses, releases;
static void handle(bool down){ if(down)presses++;else releases++; }
static void sendFn(unsigned short code, BOOL down) {
    NSEvent *event=[NSEvent keyEventWithType:NSEventTypeFlagsChanged location:NSZeroPoint modifierFlags:down ? NSEventModifierFlagFunction : 0 timestamp:0 windowNumber:0 context:nil characters:@"" charactersIgnoringModifiers:@"" isARepeat:NO keyCode:code];
    handleFn(event,handle);
}
static void advance(double s) { [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:s]]; }
int main(void) {
    @autoreleasepool {
        sendFn(kVK_Function,YES); advance(.03); sendFn(kVK_Function,NO); advance(.05);
        sendFn(kVK_Function,YES); advance(.22); sendFn(kVK_Function,NO);
        advance(.45);
        assert(!presses && !releases);
        sendFn(kVK_LeftArrow,YES);advance(.23);assert(!presses);
        sendFn(kVK_Function,YES);sendFn(kVK_Shift,YES);advance(.23);assert(!presses);
        sendFn(kVK_Function,NO);advance(.45);
        sendFn(kVK_Function,YES); advance(.24);sendFn(kVK_Function,YES);
        assert(presses==1 && releases==0);
        sendFn(kVK_Function,NO);sendFn(kVK_Function,NO);
        assert(presses==1 && releases==1);
        sendFn(kVK_Function,YES);sona_fn_monitor(false,handle);advance(.24);
        assert(presses==1 && releases==1);
        puts("Fn hold/tap, release, arrow key and teardown passed");
    }
}
