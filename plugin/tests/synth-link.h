#pragma once
#include <poll.h>

// Run with scripts/qa-vst-mcp.mjs. Keep pumping AppKit while the external
// MCP client discovers and talks to both independent shared editors.
static void stage(const char *event) {
    printf("test:%s\n", event);
    fflush(stdout);
    pollfd input{STDIN_FILENO, POLLIN, 0};
    for (int i = 0; i < 2000; ++i) {
        spin(.02);
        if (poll(&input, 1, 0) > 0) {
            char line[64]{};
            check(fgets(line, sizeof(line), stdin) != nullptr && strcmp(line, "continue\n") == 0,
                  "MCP driver");
            return;
        }
    }
    check(false, "MCP client timeout");
}
static void testLink(SynthTest &rift, SynthTest &wave) {
    for (auto *s : {&rift, &wave}) {
        s->show();
        check([js(s->web, @"return !(await unitRequest('activity')).link && "
                            "$('#labMode option[value=recent]').disabled;") boolValue],
              "private with no remembered keys at launch");
        check([js(s->web, @"const setup=JSON.parse(await unitRequest('setup',{format:'json'}));"
                           "const {command,args}=setup.mcpServers['lada-vst'];"
                           "const cli=await unitRequest('setup',{format:'codex'});"
                           "return command.endsWith('/Lada "
                           "'+(kind==='wave'?'Wave':'Rift')+'.vst3/Contents/Helpers/lada-vst-mcp')"
                           " && args.length===0 && cli.startsWith('codex mcp add lada-vst -- ')"
                           " && !(await unitRequest('activity')).link;") boolValue],
              "setup before sharing");
        check([js(s->web, @"$('#unitTuning').click();$('#unit_edo').value='24';$('#unit_edo').onchange();"
                           "$('#unitLower').click();$('#unitTuning').click();await writing;"
                           "const program=(await unitRequest('state'));return program.edo===24 && "
                           "program.transpose===-24;") boolValue],
              "lower register in 24 EDO");
        for (int i = 0; i < 4; i++) {
            s->note(true, 49 + i, i, 1, 75, 0);
            for (int j = 0; j < 7; j++)
                s->process();
            s->note(false, 49 + i, i, 1, 350);
            s->process();
        }
    }
    spin(.4);
    for (auto *s : {&rift, &wave}) {
        check([js(s->web, @"const menu=$('#labMode');if(menu.querySelector('[value=recent]').disabled)return false;"
                           "menu.value='recent';menu.onchange();return $('#labPlay').getAttribute('aria-pressed')==='true';")
                   boolValue], "audition the last MIDI phrase");
        spin(.1);
        s->process();
        check([js(s->web, @"return (await unitRequest('activity')).playing;") boolValue],
              "the private replay runs in the audio processor");
        for (int i=0;i<34;i++) s->process();
        check([js(s->web, @"const a=await unitRequest('activity');"
                           "return !a.playing && a.phrase===(kind==='rift'?4:0);") boolValue],
              "the replay ends without feeding back into fit");
    }
    check([js(rift.web,@"const menu=$('#waveGroup'), option=menu.querySelector('[value=forPart]');"
                        "if(!option||option.disabled)return false;"
                        "const before=await unitRequest('state');"
                        "menu.value='forPart';await menu.onchange();"
                        "const list=$$('#waveResults [data-voice]');"
                        "if(list.length!==8||(await unitRequest('state')).name!==before.name)return false;"
                        "list[0].click();await writing;"
                        "if($('#riftFit').getAttribute('aria-pressed')!=='true')return false;"
                        "$('#waveUndo').click();await writing;"
                        "menu.value='';await menu.onchange();return (await unitRequest('state')).name===before.name;")
               boolValue],
          "suggestions follow live MIDI, wait for an explicit choice and undo cleanly");
    stage("private");
    for (auto *s : {&rift, &wave}) {
        check([js(s->web, @"$('#unitMCP').click();await $('#linkSwitch').onclick();return "
                          @"$('#linkCode').textContent.length") intValue] == 6,
              "explicit sharing");
    }
    stage("shared");
    for (auto *s : {&rift, &wave}) {
        auto web = s->web;
        spin(.2);
        check([js(web, @"return !$('#linkReview').hidden && $$('[data-listen]').length===3 && "
                       @"$('#linkApply').disabled;") boolValue],
              "two proposals plus original");
        NSString *name = js(web, @"return (await unitRequest('state')).name");
        check([js(web,
                  @"await $('[data-listen=\"0\"]').onclick();return (await unitRequest('activity')).trying;")
                  boolValue],
              "audition A");
        s->note(true, 65, 21, 0, 0);
        check(s->process() > .00001, "audible trial");
        check([js(web, @"await $('[data-listen=\"1\"]').onclick();return (await unitRequest('state')).name;")
                  isEqual:name],
              "no automatic patch change");
        for (int i = 0; i < 8; i++)
            s->process();
        capture(web, [s->bundle.name stringByAppendingString:@" MCP.png"]);
        check([js(web, @"$('#linkClose').click();return !(await unitRequest('activity')).trying;") boolValue],
              "temporary compare");
        s->process();
        check([js(web, @"$('#unitMCP').click();await $('[data-listen=\"1\"]').onclick();return "
                       @"!$('#linkApply').disabled;") boolValue],
              "reopen B");
        if (s == &rift) {
            check([js(web, @"await $('#linkApply').onclick();return (await unitRequest('state')).name;")
                      isEqual:@"Second"],
                  "apply selected sound");
        } else {
            check([js(web, @"await $('#linkSkip').onclick();return (await unitRequest('state')).name;")
                      isEqual:name],
                  "dismiss both");
        }
        check([js(web, @"return $('#dialogError').hidden && (await unitRequest('activity')).proposals===0;")
                  boolValue],
              "no UI error");
        s->note(false, 65, 21, 0, 400);
        s->process();
    }
    stage("reviewed");
    for (auto *s : {&rift, &wave}) {
        s->hide();
        s->process();
        s->show();
        check([js(s->web, @"return !(await unitRequest('activity')).link;") boolValue],
              "reopening does not grant access");
        s->hide();
    }
    printf("Human review in both VST3 editors OK\n");
}
