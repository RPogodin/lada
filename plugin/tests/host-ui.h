#pragma once
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include <cstdio>
#include <cstdlib>

// Helpers shared by the two isolated WKWebView test hosts.
static void check(bool yes, const char *op) {
    if (!yes) {
        fprintf(stderr, "FAIL %s\n", op);
        exit(2);
    }
}
static NSString *output;
static void spin(double dt) {
    NSDate *until = [NSDate dateWithTimeIntervalSinceNow:dt];
    do {
        @autoreleasepool {
            NSEvent *event = [NSApp nextEventMatchingMask:NSEventMaskAny
                                                untilDate:[NSDate dateWithTimeIntervalSinceNow:0.005]
                                                   inMode:NSDefaultRunLoopMode
                                                  dequeue:YES];
            if (event)
                [NSApp sendEvent:event];
        }
    } while ([until timeIntervalSinceNow] > 0);
}
static id js(WKWebView *web, NSString *expr) {
    __block id answer = nil;
    __block bool done = false;
    [web callAsyncJavaScript:expr
        arguments:@{}
        inFrame:nil
        inContentWorld:WKContentWorld.pageWorld
        completionHandler:^(id obj, NSError *error) {
          if (error)
              fprintf(stderr, "JS: %s\n", error.description.UTF8String);
          answer = obj;
          done = true;
        }];
    for (int i = 0; i < 600 && !done; i++)
        spin(.04);
    if (!done)
        fprintf(stderr, "Timed out on JS: %.160s\n", expr.UTF8String);
    check(done, "JS timeout");
    return answer;
}
static void capture(WKWebView *web, NSString *name, CGRect region = CGRectNull) {
    spin(0.3);
    __block BOOL done = NO;
    WKSnapshotConfiguration *config = [WKSnapshotConfiguration new];
    config.rect = region;
    [web takeSnapshotWithConfiguration:config
                     completionHandler:^(NSImage *image, NSError *error) {
                       check(image != nil, "snapshot");
                       NSData *bytes = [[[NSBitmapImageRep alloc] initWithData:image.TIFFRepresentation]
                           representationUsingType:NSBitmapImageFileTypePNG
                                        properties:@{}];
                       check([bytes writeToFile:[output stringByAppendingPathComponent:name] atomically:YES],
                             "write snapshot");
                       done = YES;
                     }];
    for (int i = 0; i < 240 && !done; i++)
        spin(.04);
    check(done, "snapshot timeout");
}
