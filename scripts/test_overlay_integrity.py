#!/usr/bin/env python3
"""Overlay verifier contract: unchanged content, mutations and membership."""
import hashlib
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

api=runpy.run_path(str(Path(__file__).resolve().parents[1]/'workers/overlay_integrity.py'))
OverlayIntegrity=api['OverlayIntegrity'];ContextChanged=api['ContextChanged']

class OverlayContract(unittest.TestCase):
    def setUp(self):
        self.directory=tempfile.TemporaryDirectory();self.base=Path(self.directory.name)
        self.file=self.base/'artifact';self.file.write_bytes(b'original')
        self.verifier=OverlayIntegrity([{'prefix':str(self.base),'files':{'artifact':hashlib.sha256(b'original').hexdigest()}}])
        self.verifier.verify()
    def tearDown(self):
        self.verifier.close();self.directory.cleanup()
    def test_unchanged_content_needs_no_second_read(self):
        with patch.object(Path,'open',side_effect=AssertionError('unchanged file reread')):
            self.verifier.request().result(timeout=2)
    def test_same_size_mtime_preserving_content_change_is_rejected(self):
        before=self.file.stat();self.file.write_bytes(b'modified')
        os.utime(self.file,ns=(before.st_atime_ns,before.st_mtime_ns))
        with self.assertRaises(ContextChanged):self.verifier.request().result(timeout=2)
    def test_atomic_replacement_is_rejected(self):
        replacement=self.base/'replacement';replacement.write_bytes(b'modified');replacement.replace(self.file)
        with self.assertRaises(ContextChanged):self.verifier.request().result(timeout=2)
    def test_added_file_is_rejected(self):
        (self.base/'new').write_bytes(b'new')
        with self.assertRaises(ContextChanged):self.verifier.request().result(timeout=2)
    def test_removed_file_is_rejected(self):
        self.file.unlink()
        with self.assertRaises(ContextChanged):self.verifier.request().result(timeout=2)
    def test_changed_metadata_with_same_content_is_reverified(self):
        self.file.touch();self.verifier.request().result(timeout=2)
    def test_bytecode_cache_is_excluded(self):
        (self.base/'__pycache__').mkdir();(self.base/'__pycache__/cached.pyc').write_bytes(b'bytecode');(self.base/'other.pyc').write_bytes(b'bytecode')
        self.verifier.request().result(timeout=2)
    def test_directory_symlink_is_rejected(self):
        (self.base/'linked').symlink_to(self.base,target_is_directory=True)
        with self.assertRaises(ContextChanged):self.verifier.request().result(timeout=2)
    def test_retargeted_file_link_is_rejected(self):
        outside=Path(self.directory.name+'-outside');outside.write_bytes(b'original')
        try:
            self.file.unlink();self.file.symlink_to(outside);self.verifier.verify()
            other=Path(self.directory.name+'-other');other.write_bytes(b'modified')
            try:
                self.file.unlink();self.file.symlink_to(other)
                with self.assertRaises(ContextChanged):self.verifier.request().result(timeout=2)
            finally:other.unlink()
        finally:outside.unlink()

if __name__=='__main__':unittest.main()
