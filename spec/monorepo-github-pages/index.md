# Monorepo GitHub pages

Goal: publish Monorepo GitHub pages by using the monorepo git subtree to export a sibling read-only repo.

This project is a monorepo: `~/git/<organization>/<repo>`

This project contains a GitHub pages subproject: `~/git/<organization>/<repo>/<repo>.github.io`

The GitHub pages subproject uses:

- [GitHub Pages](https://pages.github.com/)
- [SvelteKit](https://svelte.dev/docs/kit/)
- [Lily Design System](https://github.com/LilyDesignSystem/lily-design-system)

## Publish

To publish the GitHub pages subproject, use git subtree to derive a sibling top-level read-only export project: `~/git/<organization>/<repo>.github.io`

`make publish` requires a clean site directory, including non-ignored
untracked files. Split the committed site before pushing. A failed or
empty split must stop before any push. Only fast-forward updates to an
existing `pages/main` are allowed. If the histories diverge, inspect the
two tips and preserve the deployed history. A push of an unchanged
subtree does not trigger a rebuild. For a workspace-only release, run
the Pages repository's deploy workflow manually after updating main.

## Maintenance

Always maintain the GitHub pages subproject: `~/git/<organization>/<repo>/<repo>.github.io`

To maintain the sibling top-level read-only export project, always use git subtree; never work directly in: `~/git/<organization>/<repo>.github.io`
