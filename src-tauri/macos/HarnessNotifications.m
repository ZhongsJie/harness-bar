#import <Foundation/Foundation.h>
#import <UserNotifications/UserNotifications.h>

typedef void (*HarnessNotificationClickCallback)(const char *);

static HarnessNotificationClickCallback harnessClickCallback = NULL;
static id harnessNotificationDelegate = nil;

static BOOL HarnessNotificationsCanUseUserNotifications(void) {
    NSString *bundleIdentifier = [[NSBundle mainBundle] bundleIdentifier];
    if (bundleIdentifier.length == 0) {
        NSLog(@"[harness-bar] notifications skipped: current process is not an app bundle");
        return NO;
    }
    return YES;
}

@interface HarnessNotificationDelegate : NSObject <UNUserNotificationCenterDelegate>
@end

@implementation HarnessNotificationDelegate

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions options))completionHandler {
    completionHandler(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionSound);
}

- (void)userNotificationCenter:(UNUserNotificationCenter *)center
didReceiveNotificationResponse:(UNNotificationResponse *)response
         withCompletionHandler:(void (^)(void))completionHandler {
    NSString *sessionId = response.notification.request.content.userInfo[@"session_id"];
    if (harnessClickCallback != NULL) {
        harnessClickCallback(sessionId.UTF8String ?: "");
    }
    completionHandler();
}

@end

void harness_notifications_init(HarnessNotificationClickCallback callback) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!HarnessNotificationsCanUseUserNotifications()) {
            return;
        }
        harnessClickCallback = callback;
        harnessNotificationDelegate = [HarnessNotificationDelegate new];
        UNUserNotificationCenter *center = [UNUserNotificationCenter currentNotificationCenter];
        center.delegate = harnessNotificationDelegate;
        [center requestAuthorizationWithOptions:(UNAuthorizationOptionAlert | UNAuthorizationOptionSound)
                              completionHandler:^(BOOL granted, NSError *error) {
            (void)granted;
            if (error != nil) {
                NSLog(@"[harness-bar] notification authorization error: %@", error);
            }
        }];
    });
}

void harness_notification_show(
    const char *identifier,
    const char *title,
    const char *body,
    const char *sessionId,
    const char *eventId,
    const char *kind
) {
    NSString *identifierValue = [NSString stringWithUTF8String:identifier];
    NSString *titleValue = [NSString stringWithUTF8String:title];
    NSString *bodyValue = [NSString stringWithUTF8String:body];
    NSString *sessionIdValue = [NSString stringWithUTF8String:sessionId];
    NSString *eventIdValue = [NSString stringWithUTF8String:eventId];
    NSString *kindValue = [NSString stringWithUTF8String:kind];

    dispatch_async(dispatch_get_main_queue(), ^{
        if (!HarnessNotificationsCanUseUserNotifications()) {
            return;
        }
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = titleValue;
        content.body = bodyValue;
        content.sound = [UNNotificationSound defaultSound];
        content.userInfo = @{
            @"session_id": sessionIdValue,
            @"event_id": eventIdValue,
            @"kind": kindValue,
        };
        UNNotificationRequest *request =
            [UNNotificationRequest requestWithIdentifier:identifierValue content:content trigger:nil];
        [[UNUserNotificationCenter currentNotificationCenter]
            addNotificationRequest:request
             withCompletionHandler:^(NSError *error) {
                if (error != nil) {
                    NSLog(@"[harness-bar] notification delivery error: %@", error);
                }
            }];
    });
}
