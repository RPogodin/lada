// The Python check reads the shipped projects back, cross-checks the MIDI
// and provides the embedded state and timed events. Use only a host's
// public plug-in interfaces to create the audio preview.
static void testStarter(SynthTest &s) {
    auto file = [&](NSString *ext) {
        NSString *name = [s.bundle.name stringByAppendingPathExtension:ext];
        return [output stringByAppendingPathComponent:name];
    };
    NSData *src = [NSData dataWithContentsOfFile:file(@"starter.json")];
    check(src != nil, "starter score");
    NSDictionary *score = [NSJSONSerialization JSONObjectWithData:src options:0 error:nil];
    NSData *program = [[NSData alloc] initWithBase64EncodedString:score[@"state"] options:0];
    NSArray *events = score[@"events"];
    int frames = [score[@"frames"] intValue];
    double tempo = [score[@"tempo"] doubleValue];
    check(frames > 48000 && frames < 48000 * 20 && tempo > 0 && events.count >= 2 && program.length > 8,
          "starter metadata");
    auto render = [&](int size, bool wide) {
        s.stop();
        MemoryStream state(const_cast<void *>(program.bytes), program.length);
        check(s.component->setState(&state) == kResultOk, "recall FL instrument");
        s.setup(wide, 48000, true);
        NSMutableData *pcm = [NSMutableData dataWithLength:frames * 2 * sizeof(float)];
        auto samples = static_cast<float *>(pcm.mutableBytes);
        NSUInteger index = 0;
        for (int at = 0; at < frames; at += size) {
            int n = std::min(frames - at, size);
            while (index < events.count) {
                NSArray *e = events[index];
                int offset = [e[0] intValue] - at;
                if (offset >= n)
                    break;
                check(offset >= 0, "ordered events");
                int velocity = [e[2] intValue];
                s.note(velocity > 0, [e[1] intValue], [e[3] intValue], 0, offset, 0, velocity / 127.f);
                ++index;
            }
            s.process(n, tempo, at);
            for (int i = 0; i < n; ++i) {
                samples[2 * (at + i)] = s.l[i];
                samples[2 * (at + i) + 1] = s.r[i];
            }
        }
        check(index == events.count, "complete performance");
        return pcm;
    };
    NSData *a = render(257, false);
    NSData *b = render(capacity, true);
    check([a isEqualToData:b], "starter must match with 32-bit and 64-bit buffers of different lengths");
    check([a writeToFile:file(@"starter.f32") atomically:YES], "starter preview");
    printf("%s: %zu notes, %d stereo frames, two identical exports\n", s.bundle.info.name, events.count / 2,
           frames);
}
