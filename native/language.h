#pragma once
#import <Foundation/Foundation.h>

// Only this preference is shared by the standalone editor and the plug-in.
// Host preferences, scores and plug-in state never carry the UI language.
static inline NSUserDefaults *LadaPreferences(void) {
    return [[NSUserDefaults alloc] initWithSuiteName:@"music.lada.editor"];
}
static inline BOOL LadaEnglish(void) {
    const char *testLanguage = getenv("LADA_LANG");
    if (testLanguage && (!strcmp(testLanguage,"en") || !strcmp(testLanguage,"ru")))
        return !strcmp(testLanguage, "en");
    NSString *code = [LadaPreferences() stringForKey:@"language"];
    if (![code isEqual:@"ru"] && ![code isEqual:@"en"])
        code = NSLocale.preferredLanguages.firstObject;
    return ![[[code componentsSeparatedByString:@"-"] firstObject] isEqual:@"ru"];
}
static inline BOOL LadaSetLanguage(id language) {
    if (![language isEqual:@"en"] && ![language isEqual:@"ru"]) return NO;
    [LadaPreferences() setObject:language forKey:@"language"];
    return YES;
}
static inline NSString *LadaPage(NSString *html) {
    return [html stringByReplacingOccurrencesOfString:@"/*LANGUAGE*/"
                                        withString:LadaEnglish() ? @"window.LADA_LANG='en';" : @"window.LADA_LANG='ru';"];
}
static inline NSString *LadaLabel(NSString *en, NSString *ru) {
    return LadaEnglish() ? en : ru;
}
