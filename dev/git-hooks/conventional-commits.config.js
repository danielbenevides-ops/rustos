/** @type {import('conventional-changelog-conventionalcommits').Options} */
module.exports = {
  types: [
    { type: 'feat', section: 'Features' },
    { type: 'fix', section: 'Bug Fixes' },
    { type: 'docs', section: 'Documentation' },
    { type: 'style', section: 'Styles', hidden: true },
    { type: 'refactor', section: 'Code Refactoring' },
    { type: 'perf', section: 'Performance Improvements' },
    { type: 'test', section: 'Tests', hidden: true },
    { type: 'chore', section: 'Chores', hidden: true },
    { type: 'build', section: 'Build System', hidden: true },
    { type: 'ci', section: 'Continuous Integration', hidden: true },
    { type: 'revert', section: 'Reverts', hidden: true },
  ],
  url: 'https://github.com/rustos/{{name}}/commit/{{hash}}',
  issueUrl: 'https://github.com/rustos/{{name}}/issues/{{id}}',
  commitUrl: 'https://github.com/rustos/{{name}}/commit/{{hash}}',
  compareUrl: 'https://github.com/rustos/{{name}}/compare/{{previousTag}}...{{currentTag}}',
};