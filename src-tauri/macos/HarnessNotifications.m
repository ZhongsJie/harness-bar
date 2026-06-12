#import <Foundation/Foundation.h>
#import <AppKit/AppKit.h>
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

static BOOL HarnessNotificationsRequestAuthorization(void) {
    if (!HarnessNotificationsCanUseUserNotifications()) {
        return NO;
    }

    NSLog(@"[harness-bar] notification authorization request started");
    __block BOOL granted = NO;
    __block BOOL completed = NO;
    __block NSError *authorizationError = nil;
    dispatch_semaphore_t semaphore = dispatch_semaphore_create(0);
    void (^requestBlock)(void) = ^{
        [NSApp activateIgnoringOtherApps:YES];
        [[UNUserNotificationCenter currentNotificationCenter]
            requestAuthorizationWithOptions:(UNAuthorizationOptionAlert | UNAuthorizationOptionSound)
                          completionHandler:^(BOOL value, NSError *error) {
                granted = value;
                authorizationError = error;
                completed = YES;
                dispatch_semaphore_signal(semaphore);
            }];
    };
    if ([NSThread isMainThread]) {
        requestBlock();
    } else {
        dispatch_async(dispatch_get_main_queue(), requestBlock);
    }
    dispatch_time_t timeout = dispatch_time(DISPATCH_TIME_NOW, (int64_t)(10 * NSEC_PER_SEC));
    if ([NSThread isMainThread]) {
        NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:10.0];
        while (!completed && [deadline timeIntervalSinceNow] > 0) {
            [[NSRunLoop currentRunLoop] runMode:NSDefaultRunLoopMode
                                     beforeDate:[NSDate dateWithTimeIntervalSinceNow:0.05]];
        }
        if (!completed) {
            NSLog(@"[harness-bar] notification authorization request timed out");
            return NO;
        }
    } else {
        if (dispatch_semaphore_wait(semaphore, timeout) != 0) {
            NSLog(@"[harness-bar] notification authorization request timed out");
            return NO;
        }
    }
    if (authorizationError != nil) {
        NSLog(@"[harness-bar] notification authorization error: %@", authorizationError);
    } else if (!granted) {
        NSLog(@"[harness-bar] notification authorization denied");
    } else {
        NSLog(@"[harness-bar] notification authorization granted");
    }
    return granted;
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
    });
}

static UNNotificationSettings *HarnessNotificationsGetSettings(void) {
    if (!HarnessNotificationsCanUseUserNotifications()) {
        return nil;
    }

    __block UNNotificationSettings *settings = nil;
    dispatch_semaphore_t semaphore = dispatch_semaphore_create(0);
    [[UNUserNotificationCenter currentNotificationCenter]
        getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *value) {
            settings = value;
            dispatch_semaphore_signal(semaphore);
        }];
    dispatch_time_t timeout = dispatch_time(DISPATCH_TIME_NOW, (int64_t)(2 * NSEC_PER_SEC));
    if (dispatch_semaphore_wait(semaphore, timeout) != 0) {
        NSLog(@"[harness-bar] notification settings query timed out");
        return nil;
    }
    return settings;
}

int harness_notifications_authorization_status(void) {
    if (!HarnessNotificationsCanUseUserNotifications()) {
        return -2;
    }
    UNNotificationSettings *settings = HarnessNotificationsGetSettings();
    return settings == nil ? -1 : (int)settings.authorizationStatus;
}

int harness_notifications_alert_setting(void) {
    if (!HarnessNotificationsCanUseUserNotifications()) {
        return -2;
    }
    UNNotificationSettings *settings = HarnessNotificationsGetSettings();
    return settings == nil ? -1 : (int)settings.alertSetting;
}

int harness_notifications_notification_center_setting(void) {
    if (!HarnessNotificationsCanUseUserNotifications()) {
        return -2;
    }
    UNNotificationSettings *settings = HarnessNotificationsGetSettings();
    return settings == nil ? -1 : (int)settings.notificationCenterSetting;
}

bool harness_notifications_request_authorization(void) {
    return HarnessNotificationsRequestAuthorization();
}

int harness_notification_show(
    const char *identifier,
    const char *title,
    const char *body,
    const char *sessionId,
    const char *eventId,
    const char *kind,
    const char *iconPath
) {
    NSString *identifierValue = [NSString stringWithUTF8String:identifier];
    NSString *titleValue = [NSString stringWithUTF8String:title];
    NSString *bodyValue = [NSString stringWithUTF8String:body];
    NSString *sessionIdValue = [NSString stringWithUTF8String:sessionId];
    NSString *eventIdValue = [NSString stringWithUTF8String:eventId];
    NSString *kindValue = [NSString stringWithUTF8String:kind];
    NSString *iconPathValue = [NSString stringWithUTF8String:iconPath];

    if (!HarnessNotificationsCanUseUserNotifications()) {
        return 1;
    }
    UNNotificationSettings *settings = HarnessNotificationsGetSettings();
    if (settings == nil) {
        return 3;
    }
    if (settings.authorizationStatus == UNAuthorizationStatusNotDetermined) {
        if (!HarnessNotificationsRequestAuthorization()) {
            return 2;
        }
        settings = HarnessNotificationsGetSettings();
    }
    if (
        settings == nil ||
        (settings.authorizationStatus != UNAuthorizationStatusAuthorized &&
         settings.authorizationStatus != UNAuthorizationStatusProvisional)
    ) {
        NSLog(@"[harness-bar] notification skipped: authorization status=%ld", (long)settings.authorizationStatus);
        return 2;
    }

    dispatch_async(dispatch_get_main_queue(), ^{
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = titleValue;
        content.body = bodyValue;
        content.sound = [UNNotificationSound defaultSound];
        content.userInfo = @{
            @"session_id": sessionIdValue,
            @"event_id": eventIdValue,
            @"kind": kindValue,
        };
        if (iconPathValue.length > 0) {
            NSURL *iconURL = [NSURL fileURLWithPath:iconPathValue];
            NSError *attachmentError = nil;
            UNNotificationAttachment *attachment =
                [UNNotificationAttachment attachmentWithIdentifier:@"harness-bar-icon"
                                                               URL:iconURL
                                                           options:nil
                                                             error:&attachmentError];
            if (attachment != nil) {
                content.attachments = @[attachment];
            } else if (attachmentError != nil) {
                NSLog(@"[harness-bar] notification icon attachment error: %@", attachmentError);
            }
        }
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
    return 0;
}
