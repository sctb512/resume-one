import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location('import_source', Path(__file__).with_name('import_source.py'))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

class ImportTests(unittest.TestCase):
    def fixture(self, root, bad_member=None):
        source = root / 'source'
        (source / '艺术气质' / '预览').mkdir(parents=True)
        path = source / '艺术气质' / '艺术气质四页01.docx'
        xml = b'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Keep text</w:t></w:r></w:p></w:body></w:document>'
        with zipfile.ZipFile(path, 'w') as package:
            package.writestr('[Content_Types].xml', '<Types/>')
            package.writestr('word/document.xml', xml)
            package.writestr('word/media/photo.png', b'opaque image bytes')
            if bad_member:
                package.writestr(bad_member, b'bad')
        (source / '艺术气质' / '预览' / '艺术气质1.jpg').write_bytes(b'reference bytes')
        return source, path

    def test_native_files_and_opaque_parts_are_preserved(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);source,path=self.fixture(root);original=path.read_bytes()
            result=module.import_source(source, root/'output')
            item=json.loads((root/'output/source.json').read_text())['templates'][0]
            self.assertEqual((root/'output'/item['original']).read_bytes(), original)
            self.assertEqual(path.read_bytes(), original)
            inventory=json.loads((root/'output'/item['inventory']).read_text())
            self.assertTrue(any(p['path']=='word/media/photo.png' for p in inventory['packageParts']))
            self.assertEqual(inventory['textNodes'][0]['text'],'Keep text')
            self.assertEqual(result['acceptedAppThemes'],0)
            self.assertEqual(json.loads((root/'output/index.json').read_text())['themes'],[])

    def test_existing_destination_is_preserved(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);source,_=self.fixture(root);out=root/'output';out.mkdir();(out/'keep').write_text('keep')
            with self.assertRaises(ValueError):module.import_source(source,out)
            self.assertEqual((out/'keep').read_text(),'keep')

    def test_failed_import_has_no_partial_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);source,_=self.fixture(root,'../outside')
            with self.assertRaises(ValueError):module.import_source(source,root/'output')
            self.assertFalse((root/'output').exists())
            self.assertFalse((root/'outside').exists())

    def test_ambiguous_reference_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory);source,_=self.fixture(root)
            (source/'艺术气质'/'预览'/'艺术气质01.jpg').write_bytes(b'second reference')
            with self.assertRaises(ValueError):module.import_source(source,root/'output')
            self.assertFalse((root/'output').exists())

if __name__=='__main__':unittest.main()
