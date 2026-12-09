import re, shutil, sys
from pathlib import Path
base = {f: Path(f'gen/flat-cbor-static{s}-n1') for f, s in (('text', ''), ('array', '-array'), ('keys', '-keys'))}
ENC = ('    let value: &Msg0 = unsafe { &*(black_box(0x2000_2000usize) as *const Msg0) };\n'
       '    black_box(cbor_static::to_slice(value, out).ok());')
for form, src in base.items():
    for mode in ('deny', 'dec', 'enc', 'denydec'):
        if form == 'array' and 'deny' in mode: continue
        name = f'flat-cbor-static-{form}-{mode}-n1'
        d = Path('gen') / name; shutil.rmtree(d, ignore_errors=True); shutil.copytree(src, d)
        (d/'Cargo.toml').write_text(re.sub(r'name = "[^"]+"', f'name = "cs-{name}"', (d/'Cargo.toml').read_text(), count=1))
        m = (d/'src/main.rs').read_text()
        if 'deny' in mode:
            m = m.replace('#[derive(cbor_static::Cbor)]\npub struct Msg0', '#[derive(cbor_static::Cbor)]\n#[serde(deny_unknown_fields)]\npub struct Msg0')
            assert 'deny_unknown_fields' in m
        if 'dec' in mode:
            m = m.replace('roundtrip::<Msg0>(input, out)', 'decode_only::<Msg0>(input, out)')
        if mode == 'enc':
            m = m.replace('#[derive(cbor_static::Cbor)]', '#[derive(cbor_static::Encode)]')
            m = re.sub(r'fn roundtrip_msg0.*\n', '', m)
            m = m.replace('    black_box(roundtrip_msg0(input, out));', ENC)
            m = m[m.index('#[panic_handler]'):]
            m = '#![no_std]\n#![no_main]\n#![allow(dead_code)]\nuse core::hint::black_box;\n' + m
        (d/'src/main.rs').write_text(m)
        print(name)
