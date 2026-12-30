#import "../src-tauri/src/pasteboard.m"
#include <assert.h>
bool sona_paste(int pid, void *field, NSInteger revision) { abort(); }
int main(void) {
    @autoreleasepool {
        NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
        [board clearContents];
        NSPasteboardItem *item = [NSPasteboardItem new];
        [item setString:@"Original" forType:NSPasteboardTypeString];
        [item setString:@"<b>Original</b>" forType:NSPasteboardTypeHTML];
        assert([board writeObjects:@[item]]);
        NSArray *items = snapshotBoard(board);
        [board clearContents];
        [board setString:@"Dictation" forType:NSPasteboardTypeString];
        restoreBoard(board, board.changeCount, items);
        assert([[board stringForType:NSPasteboardTypeString] isEqual:@"Original"]);
        assert([[board stringForType:NSPasteboardTypeHTML] isEqual:@"<b>Original</b>"]);
        NSInteger rev = board.changeCount;
        [board clearContents];
        [board setString:@"New copy" forType:NSPasteboardTypeString];
        restoreBoard(board, rev, items);
        assert([[board stringForType:NSPasteboardTypeString] isEqual:@"New copy"]);
        [board releaseGlobally];
        puts("Pasteboard: rich text and concurrent copy passed");
    }
}
