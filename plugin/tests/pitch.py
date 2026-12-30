"""Check recorded output of the isolated host, not the MIDI command values."""
import math
import struct
import sys
from pathlib import Path

def pitch(a, target, refine=False):
    # Hann-weighted projection, local search, optionally one octave below.
    w = [v * (1-math.cos(2*math.pi*i/(len(a)-1))) for i,v in enumerate(a)]
    def power(f):
        k=math.tau*f/48000
        step=complex(math.cos(k),math.sin(k))
        z=0j
        for x in w:
            z=z*step+x
        return abs(z)
    result=[]
    for base in [target, target/2, target*2]:
        f=max((base+i for i in range(-55,56,2)),key=power)
        steps = (0.25,0.04,0.005,0.001) if refine else (0.25,0.04,0.005)
        for step in steps:
            f=max((f+step*i for i in range(-6,7)),key=power)
        result.append((power(f),f))
    score,f=max(result)
    if score<0.0001: raise ValueError("silent")
    cents=1200*math.log2(f/target)
    return f, cents-1200*round(cents/1200)

for name in sys.argv[1:]:
    if name.endswith('.wav'):
        import wave
        with wave.open(name, 'rb') as wav:
            assert (wav.getframerate(), wav.getnchannels())==(48000, 2)
            width=wav.getsampwidth()
            raw=wav.readframes(96000)
            a=[int.from_bytes(raw[i:i+width],'little',signed=True)/(1<<(8*width-1))
               for i in range(0,len(raw),width*2)]
        name='fl-'+Path(name).stem
    else:
        raw=Path('target/roll-test',name+'.f32').read_bytes()
        a=struct.unpack('<%df'%(len(raw)//4),raw)
    if name.startswith('shift-'):
        # Move the first note in the fixture up by one step of 24 EDO.
        # Ignore the attack and any release tail after the 800-tick note.
        hz, error = pitch(a[3840:15360], 440.*2**(1/24), refine=True)
        print(f'{name} {hz:.3f} Hz, {error:+.3f} cent error mod octave')
        assert abs(error) < 10
        continue
    if name.startswith('meter-'):
        raw = Path('target/roll-test',name+'-right.f32').read_bytes()
        other = struct.unpack('<%df'%(len(raw)//4),raw)
        readings = []
        for side, signal in [('L', a), ('R', other)]:
            first, _ = pitch(signal[3840:15360], 440., refine=True)
            second, _ = pitch(signal[25440:36960], 440.*2**(1/24), refine=True)
            interval = 1200*math.log2(second/first)
            readings.append(interval)
            print(f'{name} {side} {first:.3f} Hz to {second:.3f} Hz, {interval:.3f} cents')
            if name == 'meter-tone':
                assert abs(interval-50.) < 0.05
        print(f'{name} channel mean {sum(readings)/len(readings):.3f} cents')
        continue
    targets=[440*2**(i/24) for i in range(4)]
    if name=='pelog':
        targets=[440,440,440*2**(141/1227),440*2**(141/1227)]
    offsets=[]
    for i,base in enumerate(targets):
        v=a[24000*i+2400:24000*i+18000]
        if max(map(abs,v))<.00001:
            print(name,i,"silent")
            continue
        hz,error=pitch(v,base)
        offsets.append(error)
        print('%s %s %.3f Hz, %.2f cent error mod octave'%(name,i,hz,error))
    if name in ('monitor','pelog','fl-reference','fl-live'):
        assert len(offsets)==4 and max(map(abs,offsets))<0.1
    if name in ('omni-restored','fl-omni','omni-vst-restored','fl-omni-vst'):
        assert len(offsets)==4 and max(map(abs,offsets))<10
