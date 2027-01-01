"""Writes a font's contextual substitutions as chained ones that chain nothing.

HarfBuzz draws both alike. harfrust before 0.16 asks the first kind whether a
letter has a form below the line and always hears no (../noto-fonts/default.nix).
"""

import sys

from fontTools.ttLib import TTFont
from fontTools.ttLib.tables import otTables


def chained(context):
    """The same rule, as a chained one with nothing before or after it."""
    rule = otTables.ChainContextSubst()
    rule.Format = context.Format
    rule.BacktrackCoverage = []
    rule.InputCoverage = context.Coverage
    rule.LookAheadCoverage = []
    rule.SubstLookupRecord = context.SubstLookupRecord
    return rule


font = TTFont(sys.argv[1])
changed = 0
for lookup in font["GSUB"].table.LookupList.Lookup:
    rules = [getattr(table, "ExtSubTable", table) for table in lookup.SubTable]
    if all(rule.LookupType == 5 and rule.Format == 3 for rule in rules):
        lookup.LookupType = 6
        lookup.SubTable = [chained(rule) for rule in rules]
        changed += 1
if not changed:
    sys.exit(f"{sys.argv[1]} has no such substitution: this step can go")
font.save(sys.argv[2])
