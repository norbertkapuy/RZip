#import <Cocoa/Cocoa.h>
#import <Sparkle/Sparkle.h>

// Owned for the lifetime of the AppKit run loop. All calls are on the main thread.
@interface RZipUpdates : NSObject <SPUUpdaterDelegate>
@property(nonatomic,strong) SPUStandardUpdaterController *controller;
@property(nonatomic,copy) void (^resumeInstall)(void);
@property(nonatomic) BOOL busy;
@end
@implementation RZipUpdates
- (instancetype)init {
    if ((self = [super init])) {
        _controller = [[SPUStandardUpdaterController alloc] initWithStartingUpdater:YES
            updaterDelegate:self userDriverDelegate:nil];
    }
    return self;
}
- (NSInteger)mode {
    SPUUpdater *u = self.controller.updater;
    return !u.automaticallyChecksForUpdates ? 0 : (u.automaticallyDownloadsUpdates ? 2 : 1);
}
- (void)setMode:(NSInteger)mode {
    SPUUpdater *u = self.controller.updater;
    u.automaticallyChecksForUpdates = mode > 0;
    u.automaticallyDownloadsUpdates = mode == 2;
}
- (BOOL)updater:(SPUUpdater *)updater shouldPostponeRelaunchForUpdate:(SUAppcastItem *)item
        untilInvokingBlock:(void (^)(void))handler {
    if (!self.busy) return NO;
    self.resumeInstall = handler;
    return YES;
}
- (void)setWorking:(BOOL)working {
    self.busy = working;
    if (!working && self.resumeInstall) {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (self.busy || !self.resumeInstall) return;
            void (^resume)(void) = self.resumeInstall;
            self.resumeInstall = nil;
            resume();
        });
    }
}
@end
