"""The VM's screen: its size, where things are on it, and its keys."""

# The VM's screen, which clicks are given as fractions of.
WIDTH, HEIGHT = 1600, 1000

# Where things are on derisk's top bar.
OVERVIEW = (0.0115, 0.013)
SEARCH = (0.028, 0.013)
SKIP_TOUR = (0.4075, 0.551)
CLOSE = (0.045, 0.013)

SHIFTED = {
    "~": "grave_accent", "!": "1", "@": "2", "#": "3", "$": "4", "%": "5",
    "^": "6", "&": "7", "*": "8", "(": "9", ")": "0", "_": "minus",
    "+": "equal", "{": "bracket_left", "}": "bracket_right", "|": "backslash",
    ":": "semicolon", '"': "apostrophe", "<": "comma", ">": "dot", "?": "slash",
}
PLAIN = {
    " ": "spc", "-": "minus", "=": "equal", "[": "bracket_left",
    "]": "bracket_right", "\\": "backslash", ";": "semicolon",
    "'": "apostrophe", ",": "comma", ".": "dot", "/": "slash",
    "`": "grave_accent", "\n": "ret",
}
