#!/usr/bin/env python3
"""Import a local DOCX collection without discarding its native package parts.

The source stays in staging until fonts, JSON field bindings and visual parity
are verified. Only accepted renderer packages belong in the app's index.json.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import sys
import tempfile
import unicodedata
import xml.etree.ElementTree as ET
import zipfile

W = '{http://schemas.openxmlformats.org/wordprocessingml/2006/main}'
MAX_FILE = 16 * 1024 * 1024
MAX_EXPANDED = 128 * 1024 * 1024
MAX_MEMBER = 24 * 1024 * 1024
PREFIXES = {'简约优雅': 'elegant', '文艺清新': 'literary', '活泼明朗': 'bright', '简洁经典': 'classic', '艺术气质': 'artistic'}

def sha(data):
    return hashlib.sha256(data).hexdigest()

def canonical(name):
    normalized = unicodedata.normalize('NFKC', name).casefold()
    # The supplied multi-page reference sheets omit 四页 and leading zeroes.
    normalized = normalized.replace('四页', '')
    return re.sub(r'\d+', lambda m: str(int(m[0])), normalized)

def package_inventory(path):
    raw = path.read_bytes()
    if len(raw) > MAX_FILE:
        raise ValueError(f'Input exceeds 16 MiB: {path.name}')
    fonts = set()
    text_nodes, geometry, parts, relationships = [], [], [], []
    counts = Counter()
    with zipfile.ZipFile(path) as archive:
        entries = archive.infolist()
        if len(entries) > 4000 or sum(info.file_size for info in entries) > MAX_EXPANDED:
            raise ValueError(f'Expanded package too large: {path.name}')
        seen = set()
        for info in entries:
            name = PurePosixPath(info.filename)
            if name.is_absolute() or '..' in name.parts or '\\' in info.filename or info.filename in seen:
                raise ValueError(f'Invalid or duplicate ZIP path: {path.name}')
            seen.add(info.filename)
            if info.is_dir():
                continue
            if info.file_size > MAX_MEMBER:
                raise ValueError(f'ZIP member too large: {path.name}')
            data = archive.read(info)
            parts.append({'path': info.filename, 'bytes': len(data), 'sha256': sha(data), 'preserve': True})
            if not info.filename.endswith(('.xml', '.rels')):
                if info.filename.startswith('word/media/'):
                    counts['media'] += 1
                continue
            if b'<!DOCTYPE' in data.upper() or b'<!ENTITY' in data.upper():
                raise ValueError(f'XML entities are not accepted: {path.name}')
            root = ET.fromstring(data)
            if info.filename.endswith('.rels'):
                for rel in root:
                    relationships.append({'part': info.filename, 'id': rel.get('Id'), 'type': rel.get('Type'), 'target': rel.get('Target'), 'external': rel.get('TargetMode') == 'External'})
            if not info.filename.startswith('word/'):
                continue
            for node in root.iter():
                local = node.tag.rsplit('}', 1)[-1]
                if local in ('drawing', 'pict', 'tbl', 'txbxContent', 'anchor', 'inline', 'sectPr', 'AlternateContent', 't'):
                    counts[local] += 1
                if node.tag == W + 'rFonts':
                    fonts.update(value for key, value in node.attrib.items() if key in (W+'ascii', W+'hAnsi', W+'eastAsia', W+'cs') and value)
                if node.tag == W + 'sectPr':
                    geometry.append({'part': info.filename, 'properties': [{'tag': child.tag.rsplit('}', 1)[-1], 'attributes': {key.rsplit('}', 1)[-1]: val for key, val in child.attrib.items()}} for child in node if child.tag in [W+'pgSz', W+'pgMar', W+'cols', W+'type', W+'titlePg']]})
            # Store stable native text locators. Choice and Fallback text stay
            # separate so a later binding must keep both representations aligned.
            def visit(node, locator):
                if node.tag == W+'t' and node.text:
                    text_nodes.append({'part': info.filename, 'path': locator, 'text': node.text})
                siblings = Counter()
                for child in node:
                    siblings[child.tag] += 1
                    visit(child, locator + '/' + child.tag + f'[{siblings[child.tag]}]')
            if re.fullmatch(r'word/(document|header\d+|footer\d+)\.xml', info.filename):
                visit(root, root.tag+'[1]')
        if 'word/document.xml' not in seen or '[Content_Types].xml' not in seen:
            raise ValueError(f'Not a Word document: {path.name}')
    return {'sha256': sha(raw), 'bytes': len(raw), 'packageParts': parts, 'fonts': sorted(fonts), 'geometry': geometry, 'counts': dict(counts), 'relationships': relationships, 'textNodes': text_nodes}

def import_source(source, destination):
    source = source.resolve(strict=True)
    if not source.is_dir() or destination.exists():
        raise ValueError('Source must be a directory and output must be a new path.')
    destination = destination.absolute()
    if source == destination or source in destination.parents or destination in source.parents:
        raise ValueError('Source and output must be separate directories.')
    if not destination.parent.is_dir():
        raise ValueError('The output parent must exist.')
    files = sorted(path for path in source.rglob('*') if path.is_file() and not path.name.startswith('._') and path.suffix.lower()=='.docx')
    if not files or len(files)>500:
        raise ValueError('Expected 1 to 500 DOCX templates.')
    images = {}
    for path in sorted(source.rglob('*')):
        if path.is_file() and not path.name.startswith('._') and path.suffix.lower() in ('.jpg','.jpeg','.png'):
            images.setdefault((path.relative_to(source).parts[0], canonical(path.stem)), []).append(path)
    entries, used = [], set()
    groups = Counter()
    # Atomic import: failed inspection never leaves a partially indexed source.
    with tempfile.TemporaryDirectory(prefix='.docx-import-', dir=destination.parent) as staging:
        root = Path(staging)
        for path in files:
            rel = path.relative_to(source)
            if path.is_symlink():
                raise ValueError('Symbolic-link inputs are not accepted.')
            group = rel.parts[0]
            ordinal = re.search(r'(\d+)$', path.stem)
            suffix = f'{int(ordinal[1]):02d}' if ordinal else sha(rel.as_posix().encode())[:8]
            role = 'cover' if '封面' in path.stem else 'single' if '单页' in path.stem else 'multipage'
            template_id = f"docx-{PREFIXES.get(group, sha(group.encode())[:8])}-{role}-{suffix}"
            if template_id in used:
                raise ValueError(f'Duplicate template identifier: {template_id}')
            used.add(template_id)
            inventory = package_inventory(path)
            target = root/'templates'/template_id
            target.mkdir(parents=True)
            shutil.copyfile(path, target/'original.docx')
            if sha((target/'original.docx').read_bytes()) != inventory['sha256']:
                raise ValueError('Preserved source digest mismatch.')
            refs = images.get((group, canonical(path.stem)), [])
            if len(refs) != 1:
                raise ValueError(f'Expected one matching reference image for {rel}, got {len(refs)}')
            reference = refs[0]
            shutil.copyfile(reference, target/('reference'+reference.suffix.lower()))
            inventory.update({'id': template_id, 'name': path.stem, 'group': group, 'role': role, 'sourcePath': rel.as_posix(), 'reference': {'file': 'reference'+reference.suffix.lower(), 'sha256': sha(reference.read_bytes())}, 'migrationComplete': False, 'acceptance': {'nativePackagePreserved': True, 'fontParity': 'pending', 'jsonBindings': 'pending', 'visualParity': 'pending', 'dynamicContent': 'pending'}})
            (target/'inventory.json').write_text(json.dumps(inventory,ensure_ascii=False,indent=2)+'\n')
            entries.append({'id':template_id,'name':path.stem,'category':group,'role':role,'original':f'templates/{template_id}/original.docx','sha256':inventory['sha256'],'inventory':f'templates/{template_id}/inventory.json','status':'awaiting-renderer-and-fidelity-review'})
            groups[group]+=1
        manifest={'kind':'resume-one-docx-staging','version':1,'name':'原稿简历模板','templateCount':len(entries),'groups':dict(groups),'templates':entries,'migrationComplete':False}
        (root/'source.json').write_text(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n')
        # This is the production source index. Add entries only after an actual
        # app-compatible renderer and all four acceptance checks pass.
        (root/'index.json').write_text('{"version":1,"themes":[]}\n')
        root.rename(destination)
    return {'source':str(source),'output':str(destination),'templates':len(entries),'preservedPackages':len(entries),'referenceImages':len(entries),'acceptedAppThemes':0,'migrationComplete':False}

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--source',required=True,type=Path)
    parser.add_argument('--out',required=True,type=Path)
    args=parser.parse_args()
    try:
        result=import_source(args.source,args.out)
    except (OSError, ValueError, zipfile.BadZipFile, ET.ParseError) as error:
        print(json.dumps({'ok':False,'error':str(error)},ensure_ascii=False))
        return 1
    print(json.dumps({'ok':True,'result':result},ensure_ascii=False))
    return 0

if __name__=='__main__':
    sys.exit(main())
