# 16 — The `snomed` command line

What every `snomed` subcommand promises to the person or script that runs it.
What each one computes is in the spec of the crate it calls.

## Rules

1. Standard output carries the answer and nothing else, and two runs of one
   command on the same input print the same bytes (spec/09 rule 6). Anything
   that varies between runs, such as elapsed time, goes to standard error.
   `fake` without `--seed` is the one exception: its answer includes the
   seed it picked, which repeats it (spec/15 rule 10).
2. A command that reads a release directory MUST name every file it skipped
   (spec/02 rule 3), with the reason. `load` does so in its answer, the
   others on standard error.
3. A command with no data to answer from MUST fail, never print an empty
   answer. No release file for the view: `load`. No concepts: `lookup`,
   `ecl` and `validate`. No OWL axiom that can be parsed: `classify` and
   `nnf`. No exportable file: directory `export`. `lookup` also fails for a concept that
   is not in the release, and `classify` and `nnf` fail for one that is neither
   loaded from the release nor named by an axiom. A query that matches nothing in a loaded release is
   an answer.
4. `validate` MUST list, in its report, each file that is named as a release
   file of the requested view, or is named like a release file but has a name
   that cannot be read (spec/02 rule 7), and was not loaded: "no issues found" covers
   only the files that were read. Such a file alone does not make it fail,
   because editions may ship reference sets this workspace does not model.
5. An error about a file MUST name the file.
6. If the reader of standard output goes away, as in `snomed ecl … | head`,
   the command ends quietly with its usual status. Any other failure to write
   the answer is an error.
   Single-file export streams to standard output. Earlier rows can already
   have been written when a later row fails. The embedding API returns text.
7. The exit status is 0 on success and 1 on any error, findings from
   `validate` included.
8. `ecl` on a member-of field selection that is not a set of concepts (spec/10
   rule 23) MUST print `N row(s)`, then one line per row holding
   tab-separated `name=value` pairs, in the order the columns were selected, or
   in name order for `[*]`. A selection that is a set of concepts is printed
   like any other query.
9. `ecl --alias NAME=SCTID`, which may be repeated, supplies the scheme that
   `NAME#code` refers to (spec/10). A value of any other shape MUST fail,
   naming the option and the value.
10. `snomed` with no arguments MUST print the help that `snomed --help`
    prints to standard output, nothing to standard error, and exit 0.
