// Vector master for the four-bar Lada mark. Draw each macOS icon size directly.
#import <Cocoa/Cocoa.h>

static void shape(CGFloat x,CGFloat y,CGFloat w,CGFloat h,CGFloat r,NSColor *color){
    [color setFill];
    [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(x,y,w,h) xRadius:r yRadius:r] fill];
}
static NSData *draw(int pixels){
    NSBitmapImageRep *image=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
        pixelsWide:pixels pixelsHigh:pixels bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
        isPlanar:NO colorSpaceName:NSCalibratedRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext=[NSGraphicsContext graphicsContextWithBitmapImageRep:image];
    NSAffineTransform *scale=[NSAffineTransform transform];
    [scale scaleBy:pixels/1024.0];[scale concat];
    shape(98,86,828,834,186,[NSColor colorWithRed:0.07 green:0.08 blue:0.09 alpha:0.22]);
    shape(96,102,832,832,184,[NSColor colorWithRed:0.13 green:0.145 blue:0.17 alpha:1]);
    NSColor *mint=[NSColor colorWithRed:0.53 green:0.89 blue:0.75 alpha:1];
    shape(218,248,102,224,51,mint);
    shape(380,330,102,344,51,mint);
    shape(542,432,102,344,51,mint);
    shape(704,530,102,146,51,mint);
    [NSGraphicsContext restoreGraphicsState];
    return [image representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
}
int main(int argc,char **argv){
    @autoreleasepool {
        if(argc!=2)return 2;
        for(NSNumber *size in @[@16,@32,@128,@256,@512])for(int scale=1;scale<=2;scale++){
            NSString *file=[NSString stringWithFormat:@"%s/icon_%@x%@%@.png",argv[1],size,size,scale==1?@"":@"@2x"];
            if(![draw(size.intValue*scale) writeToFile:file atomically:YES])return 1;
        }
    }
    return 0;
}
