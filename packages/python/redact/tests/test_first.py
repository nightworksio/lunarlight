"""The program the documentation opens with (first.py) prints what its
comments say."""

from __future__ import annotations

import runpy
from pathlib import Path

import pytest


def test_the_first_program_prints_no_secret(capsys: pytest.CaptureFixture[str]) -> None:
    runpy.run_path(str(Path(__file__).with_name("first.py")), run_name="__main__")
    assert capsys.readouterr().out == "[REDACTED]\nlogin failed for [REDACTED]\n"
