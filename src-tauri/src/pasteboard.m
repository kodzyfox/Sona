#import <AppKit/AppKit.h>

// Keep copies only during a paste. Never log, persist or restore password
// manager items, promised files or an incomplete set of representations.
static NSArray *snapshotBoard(NSPasteboard *board) {
    NSMutableArray *copies = [NSMutableArray array];
    NSUInteger remaining = 16 * 1024 * 1024;
    NSArray *items = board.pasteboardItems;
    if (!items || items.count > 128) return nil;
    for (NSPasteboardItem *item in items) {
        NSPasteboardItem *copy = [NSPasteboardItem new];
        if (!item.types.count) return nil;
        for (NSString *type in item.types) {
            if ([type isEqual:@"org.nspasteboard.ConcealedType"] ||
                [type isEqual:@"org.nspasteboard.TransientType"] ||
                [type localizedCaseInsensitiveContainsString:@"promise"]) return nil;
        }
        for (NSString *type in item.types) {
            NSData *data = [item dataForType:type];
            if (!data || data.length > remaining || ![copy setData:data forType:type]) return nil;
            remaining -= data.length;
        }
        [copies addObject:copy];
    }
    return copies;
}

static void restoreBoard(NSPasteboard *board, NSInteger revision, NSArray *items) {
    if (!items || board.changeCount != revision) return;
    [board clearContents];
    if (items.count) [board writeObjects:items];
}

extern bool sona_paste(int pid, void *field, NSInteger revision);

// 0 sent, 1 manual fallback, 2 clipboard error, 3 concurrent copy.
int sona_copy_paste(int pid, void *field, const uint8_t *bytes, size_t length) {
    @autoreleasepool {
        NSPasteboard *board = NSPasteboard.generalPasteboard;
        NSInteger before = board.changeCount;
        NSArray *items = snapshotBoard(board);
        NSString *text = [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding];
        if (!text.length) return 2;
        if (board.changeCount != before) return 3;
        NSInteger cleared = [board clearContents];
        if (![board setString:text forType:NSPasteboardTypeString]) {
            restoreBoard(board, cleared, items);
            return 2;
        }
        NSInteger revision = board.changeCount;
        if (![[board stringForType:NSPasteboardTypeString] isEqual:text]) return 3;
        if (!sona_paste(pid, field, revision)) return board.changeCount == revision ? 1 : 3;
        // A posted key event may not have reached the editor yet.
        if (items) dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 650 * NSEC_PER_MSEC),
            dispatch_get_main_queue(), ^{ restoreBoard(board, revision, items); });
        return 0;
    }
}

void sona_finish_test_paste(void) {
    @autoreleasepool {
        [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.8]];
    }
}
