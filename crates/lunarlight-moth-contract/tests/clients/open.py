"""The canvas client in Python with open types: the answers it takes that its
contract does not name, and those it refuses all the same."""

import json
import sys

sys.path.insert(0, sys.argv[1])

from contract import Client, ClientError, types  # noqa: E402

TAKEN = [
    {"tone": "calm", "shapes": [{"kind": "circle", "radius": 2.5}], "reach": "all"},
    {"tone": "calm", "shapes": [], "reach": {"only": ["a"]}},
    {"tone": "odd", "shapes": [{"kind": "star", "points": {"n": 5}}], "reach": "some"},
    {"tone": "calm", "shapes": [], "reach": {"except": ["a"]}},
]
REFUSED = [
    {"tone": 1, "shapes": []},
    {"tone": "calm", "shapes": [{"kind": "circle"}]},
    {"tone": "calm", "shapes": [{"kind": 1}]},
    {"tone": "calm", "shapes": [{"points": 5}]},
    {"tone": "calm", "shapes": ["star"]},
    {"tone": "calm", "shapes": [], "reach": {"only": 1}},
    {"tone": "calm", "shapes": [], "reach": {"except": 1, "but": 2}},
    {"tone": "calm", "shapes": [], "reach": 3},
    {"tone": "calm", "shapes": [], "reach": [3]},
]

MARKS = [{"width": 2, "ink": "red"}, {"gap": 3}, {"width": 2}]
SETTINGS = [{"font-size": 12}, {"line-height": {"gap": 2}}, {"font-size": "big"}]


class Fake:
    """A transport that keeps what it is sent and answers in turn."""

    def __init__(self, answers):
        self.answers = list(answers)
        self.sent = []

    def send(self, method, target, headers, body):
        self.sent.append(body)
        status, answer = self.answers.pop(0)
        return status, answer, {}


fake = Fake(
    [(200, json.dumps(answer).encode()) for answer in TAKEN + REFUSED + MARKS + SETTINGS]
    + [(204, b"")] * (len(TAKEN) + 1)
)
client = Client(fake)

canvases = [client.show_canvas() for _ in TAKEN]
assert isinstance(canvases[0].shapes[0], types.ShapeCircle), canvases[0]
assert canvases[0].reach == "all", canvases[0]
assert isinstance(canvases[1].reach, types.CanvasReachOnly), canvases[1]
assert canvases[2].tone == "odd", canvases[2]
assert canvases[2].shapes == [types.ShapeUnrecognised(value=TAKEN[2]["shapes"][0])], canvases[2]
assert canvases[2].reach == types.CanvasReachUnrecognised(value="some"), canvases[2]
assert canvases[3].reach == types.CanvasReachUnrecognised(value={"except": ["a"]}), canvases[3]

for refused in REFUSED:
    try:
        client.show_canvas()
    except ClientError:
        pass
    else:
        raise AssertionError(f"{refused} was taken")

assert client.show_mark() == types.Stroke(width=2, ink="red")
assert client.show_mark() == types.Dash(gap=3)
try:
    client.show_mark()
except ClientError:
    pass
else:
    raise AssertionError("a mark that is neither was taken")

assert client.show_setting() == types.BodySettingFontSize(font_size=12)
assert client.show_setting() == types.BodySettingLineHeight(line_height=types.Dash(gap=2))
try:
    client.show_setting()
except ClientError:
    pass
else:
    raise AssertionError("a setting of another type was taken")
client.set(body=types.BodySettingFontFamily(font_family="serif"))
assert json.loads(fake.sent[-1]) == {"font-family": "serif"}, fake.sent[-1]

for canvas, taken in zip(canvases, TAKEN):
    client.hang_canvas(body=canvas)
    assert json.loads(fake.sent[-1]) == taken, fake.sent[-1]

print("it conforms")
