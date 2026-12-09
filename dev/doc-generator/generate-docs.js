#!/usr/bin/env node

/**
 * Generate documentation structure for rustOS projects
 * Supports mdBook (Rust) and Sphinx (Python/C/C++)
 */

const fs = require('fs');
const path = require('path');

function ensureDir(dir) {
    if (!fs.existsSync(dir)) {
        fs.mkdirSync(dir, { recursive: true });
    }
}

function generateMdBook(projectName, description) {
    const bookDir = 'book';
    ensureDir(bookDir);
    ensureDir(path.join(bookDir, 'src'));

    // book.toml
    const bookToml = `[book]
authors = ["rustOS Team <team@rustos.org>"]
language = "en"
multilingual = false
src = "src"
title = "${projectName}"
description = "${description}"
website = "https://github.com/rustos/${projectName}"
repo = "https://github.com/rustos/${projectName}"
edition = "2021"

[build]
build-dir = "../docs"
create-missing = false

[output.html]
default-theme = "rust"
theme = "rust"
git-repository-url = "https://github.com/rustos/${projectName}"
git-repository-icon = "fa-github"
edit-url-template = "https://github.com/rustos/${projectName}/edit/main/book/src/{path}"
no-section-label = false
section-label = "📖 "
fold = {
    enable = true,
    level = 2
}
curly-quotes = true
mathjax-support = false
highlight-code = true
extra-css = ["custom.css"]
extra-js = ["custom.js"]
favicon = "favicon.svg"
logo = "logo.svg"

[output.html.search]
enable = true
limit-results = 10
teaser-word-count = 30
use-boolean-and = true
boost-header = 2
boost-header-level = 1
boost-url = 1
trim-title = " - ${projectName} Documentation"

[output.html.print]
enable = true
page-size = "a4"
margin = "2cm"

[output.html.copy-fonts]
enable = true
`;

    fs.writeFileSync(path.join(bookDir, 'book.toml'), bookToml);

    // SUMMARY.md
    const summary = `# Summary

- [Introduction](README.md)
- [Getting Started](getting-started.md)
  - [Installation](getting-started/installation.md)
  - [Quick Start](getting-started/quick-start.md)
  - [Configuration](getting-started/configuration.md)
- [User Guide](user-guide/)
  - [Basic Usage](user-guide/basic-usage.md)
  - [Advanced Features](user-guide/advanced.md)
  - [Examples](user-guide/examples.md)
- [API Reference](api/)
  - [Core Module](api/core.md)
  - [CLI Interface](api/cli.md)
- [Development](development/)
  - [Contributing](development/contributing.md)
  - [Building from Source](development/building.md)
  - [Testing](development/testing.md)
  - [Packaging](development/packaging.md)
- [Architecture](architecture/)
  - [Overview](architecture/overview.md)
  - [Design Decisions](architecture/decisions.md)
- [FAQ](faq.md)
- [Changelog](changelog.md)
- [License](license.md)
`;

    fs.writeFileSync(path.join(bookDir, 'src', 'SUMMARY.md'), summary);

    // README.md
    const readme = `# ${projectName}

${description}

## Overview

${projectName} is a rustOS project designed for system programming with focus on safety, performance, and maintainability.

## Quick Links

- [Getting Started](getting-started.md)
- [API Reference](api/core.md)
- [Examples](user-guide/examples.md)
- [GitHub Repository](https://github.com/rustos/${projectName})

## Installation

\`\`\`bash
# From source
cargo install --git https://github.com/rustos/${projectName}

# From rustOS repository
xbps-install ${projectName}
\`\`\`

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](../LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](../LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
`;

    fs.writeFileSync(path.join(bookDir, 'src', 'README.md'), readme);

    // Create chapter files
    const chapters = [
        'getting-started/installation.md',
        'getting-started/quick-start.md',
        'getting-started/configuration.md',
        'user-guide/basic-usage.md',
        'user-guide/advanced.md',
        'user-guide/examples.md',
        'api/core.md',
        'api/cli.md',
        'development/contributing.md',
        'development/building.md',
        'development/testing.md',
        'development/packaging.md',
        'architecture/overview.md',
        'architecture/decisions.md',
        'faq.md',
        'changelog.md',
        'license.md'
    ];

    for (const chapter of chapters) {
        const chapterPath = path.join(bookDir, 'src', chapter);
        ensureDir(path.dirname(chapterPath));
        
        const title = chapter.split('/').pop()?.replace('.md', '').replace(/-/g, ' ').replace(/\b\w/g, l => l.toUpperCase()) || 'Chapter';
        
        const content = `# ${title}

TODO: Write content for ${title}.

## See Also

- [GitHub Repository](https://github.com/rustos/${projectName})
- [Issue Tracker](https://github.com/rustos/${projectName}/issues)
`;
        
        fs.writeFileSync(chapterPath, content);
    }

    // Custom CSS
    const customCss = `/* Custom styles for ${projectName} documentation */

:root {
    --rust-color: #dea584;
    --rust-dark: #b8860b;
}

.nav-chapters a:hover,
.menu-link:hover {
    color: var(--rust-color);
}

.code-header {
    background: #1e1e1e;
    border-bottom: 1px solid #333;
}

.highlight .kd { color: #dea584; }    /* Keyword */
.highlight .kn { color: #dea584; }    /* Keyword.Namespace */
.highlight .kp { color: #dea584; }    /* Keyword.Pseudo */
.highlight .kr { color: #dea584; }    /* Keyword.Reserved */
.highlight .kt { color: #dea584; }    /* Keyword.Type */

.highlight .nc { color: #dea584; }    /* Name.Class */
.highlight .nf { color: #8fa1b3; }    /* Name.Function */
.highlight .nn { color: #dea584; }    /* Name.Namespace */
.highlight .no { color: #dea584; }    /* Name.Constant */

.highlight .s  { color: #a5c261; }    /* String */
.highlight .s1 { color: #a5c261; }    /* String.Single */
.highlight .s2 { color: #a5c261; }    /* String.Double */

.highlight .c  { color: #6a9955; }    /* Comment */
.highlight .c1 { color: #6a9955; }    /* Comment.Single */
.highlight .cm { color: #6a9955; }    /* Comment.Multiline */
`;

    fs.writeFileSync(path.join(bookDir, 'src', 'custom.css'), customCss);

    // Custom JS
    const customJs = `// Custom JavaScript for ${projectName} documentation

document.addEventListener('DOMContentLoaded', function() {
    // Add copy buttons to code blocks
    document.querySelectorAll('pre code').forEach(function(codeBlock) {
        const button = document.createElement('button');
        button.className = 'copy-button';
        button.textContent = 'Copy';
        button.addEventListener('click', function() {
            navigator.clipboard.writeText(codeBlock.textContent);
            button.textContent = 'Copied!';
            setTimeout(() => button.textContent = 'Copy', 2000);
        });
        codeBlock.parentNode.style.position = 'relative';
        codeBlock.parentNode.appendChild(button);
    });

    // Add keyboard shortcuts
    document.addEventListener('keydown', function(e) {
        // '/' to focus search
        if (e.key === '/' && !e.target.matches('input, textarea')) {
            e.preventDefault();
            const searchInput = document.querySelector('.search-input input');
            if (searchInput) searchInput.focus();
        }
        
        // 'g h' to go home
        if (e.key === 'g' && !e.target.matches('input, textarea')) {
            window.location.href = '/';
        }
    });
});
`;

    fs.writeFileSync(path.join(bookDir, 'src', 'custom.js'), customJs);

    console.log(`Generated mdBook structure in ${bookDir}/`);
}

function generateSphinx(projectName, description, language = 'python') {
    const docsDir = 'docs';
    ensureDir(docsDir);
    ensureDir(path.join(docsDir, 'source'));

    // conf.py
    const confPy = `# Configuration file for the Sphinx documentation builder.
#
# This file only contains a selection of the most common options. For a full
# list see the documentation:
# https://www.sphinx-doc.org/en/master/usage/configuration.html

# -- Path setup --------------------------------------------------------------

import os
import sys
sys.path.insert(0, os.path.abspath('../src'))

# -- Project information -----------------------------------------------------

project = '${projectName}'
copyright = '2026, rustOS Team'
author = 'rustOS Team'
release = '1.0.0'
version = '1.0.0'

# -- General configuration ---------------------------------------------------

extensions = [
    'sphinx.ext.autodoc',
    'sphinx.ext.autosummary',
    'sphinx.ext.viewcode',
    'sphinx.ext.napoleon',
    'sphinx.ext.intersphinx',
    'sphinx.ext.todo',
    'sphinx.ext.coverage',
    'sphinx.ext.mathjax',
    'sphinx.ext.ifconfig',
    'sphinx.ext.githubpages',
    'sphinx_copybutton',
    'sphinx_design',
    'myst_parser',
]

templates_path = ['_templates']
exclude_patterns = ['_build', 'Thumbs.db', '.DS_Store']

# -- Options for HTML output -------------------------------------------------

html_theme = 'furo'
html_title = '${projectName} Documentation'
html_short_title = '${projectName}'
html_logo = '_static/logo.svg'
html_favicon = '_static/favicon.svg'
html_static_path = ['_static']
html_css_files = ['custom.css']
html_js_files = ['custom.js']

html_theme_options = {
    'source_repository': 'https://github.com/rustos/${projectName}',
    'source_branch': 'main',
    'source_directory': 'docs/source/',
    'announcement': 'This documentation is for ${projectName} ${version}.',
    'light_css_variables': {
        'color-brand-primary': '#dea584',
        'color-brand-content': '#b8860b',
    },
    'dark_css_variables': {
        'color-brand-primary': '#dea584',
        'color-brand-content': '#b8860b',
    },
    'footer_icons': [
        {
            'name': 'GitHub',
            'url': 'https://github.com/rustos/${projectName}',
            'html': '<svg stroke="currentColor" fill="currentColor" stroke-width="0" viewBox="0 0 16 16"><path fill-rule="evenodd" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>',
            'class': '',
        },
    ],
}

# -- Options for autodoc -----------------------------------------------------

autodoc_default_options = {
    'members': True,
    'member-order': 'bysource',
    'special-members': '__init__',
    'undoc-members': True,
    'exclude-members': '__weakref__',
}

autodoc_typehints = 'description'
autodoc_typehints_format = 'short'

# -- Options for autosummary -------------------------------------------------

autosummary_generate = True
autosummary_imported_members = True

# -- Options for napoleon ----------------------------------------------------

napoleon_google_docstring = True
napoleon_numpy_docstring = True
napoleon_include_init_with_doc = False
napoleon_include_private_with_doc = False
napoleon_include_special_with_doc = True
napoleon_use_admonition_for_examples = False
napoleon_use_admonition_for_notes = False
napoleon_use_admonition_for_references = False
napoleon_use_ivar = False
napoleon_use_param = True
napoleon_use_rtype = True
napoleon_preprocess_types = False
napoleon_type_aliases = None
napoleon_attr_annotations = True

# -- Options for intersphinx -------------------------------------------------

intersphinx_mapping = {
    'python': ('https://docs.python.org/3', None),
    'rust': ('https://doc.rust-lang.org/', None),
}

# -- Options for todo --------------------------------------------------------

todo_include_todos = True

# -- Options for copybutton --------------------------------------------------

copybutton_prompt_text = r'>>> |\\.\\.\\. |\\$ |In \\[\\d*\\]: | {2,5}\\.\\.\\. : | {5,8}: '
copybutton_prompt_is_regexp = True
copybutton_only_copy_prompt_lines = False

# -- Options for myst_parser -------------------------------------------------

myst_enable_extensions = [
    'colon_fence',
    'deflist',
    'dollarmath',
    'fieldlist',
    'html_admonition',
    'html_image',
    'linkify',
    'replacements',
    'smartquotes',
    'strikethrough',
    'substitution',
    'tasklist',
]

myst_heading_anchors = 3
`;

    fs.writeFileSync(path.join(docsDir, 'source', 'conf.py'), confPy);

    // index.rst
    const indexRst = `.. ${projectName} documentation master file

${projectName} Documentation
${"=".repeat(projectName.length + 14)}

${description}

.. toctree::
   :maxdepth: 2
   :caption: Contents:

   getting-started/index
   user-guide/index
   api/index
   development/index
   architecture/index
   faq
   changelog
   license

Indices and tables
==================

* :ref:\`genindex\`
* :ref:\`modindex\`
* :ref:\`search\`

Links
=====

* `GitHub Repository <https://github.com/rustos/${projectName}>`_
* `Issue Tracker <https://github.com/rustos/${projectName}/issues>`_
* `Discussions <https://github.com/rustos/${projectName}/discussions>`_
`;

    fs.writeFileSync(path.join(docsDir, 'source', 'index.rst'), indexRst);

    // Create chapter directories and files
    const chapters = [
        'getting-started/index.rst',
        'getting-started/installation.rst',
        'getting-started/quick-start.rst',
        'getting-started/configuration.rst',
        'user-guide/index.rst',
        'user-guide/basic-usage.rst',
        'user-guide/advanced.rst',
        'user-guide/examples.rst',
        'api/index.rst',
        'api/core.rst',
        'api/cli.rst',
        'development/index.rst',
        'development/contributing.rst',
        'development/building.rst',
        'development/testing.rst',
        'development/packaging.rst',
        'architecture/index.rst',
        'architecture/overview.rst',
        'architecture/decisions.rst',
        'faq.rst',
        'changelog.rst',
        'license.rst'
    ];

    for (const chapter of chapters) {
        const chapterPath = path.join(docsDir, 'source', chapter);
        ensureDir(path.dirname(chapterPath));
        
        const title = chapter.split('/').pop()?.replace('.rst', '').replace(/-/g, ' ').replace(/\b\w/g, l => l.toUpperCase()) || 'Chapter';
        const underline = '='.repeat(title.length);
        
        const content = `${title}
${underline}

.. todo:: Write content for ${title}.

See Also
--------

* \`GitHub Repository <https://github.com/rustos/${projectName}>\`_
* \`Issue Tracker <https://github.com/rustos/${projectName}/issues>\`_
`;
        
        fs.writeFileSync(chapterPath, content);
    }

    // Custom CSS
    const customCss = `/* Custom styles for ${projectName} documentation */

:root {
    --rust-color: #dea584;
    --rust-dark: #b8860b;
}

.wy-side-scroll {
    width: 300px;
}

.wy-nav-content-wrap {
    background: var(--color-background-primary);
}

.wy-nav-side {
    background: var(--color-background-secondary);
}

.rst-content .section > h1,
.rst-content .section > h2,
.rst-content .section > h3 {
    color: var(--color-brand-primary);
}

.rst-content a {
    color: var(--color-brand-content);
}

.rst-content a:hover {
    color: var(--color-brand-primary);
}

.highlight {
    background: var(--color-background-secondary);
    border-radius: 4px;
}

.code-header {
    background: var(--color-background-secondary);
    border-bottom: 1px solid var(--color-border);
}

.wy-menu-vertical a:hover {
    background: var(--color-brand-primary);
    color: white;
}

.wy-menu-vertical .current a {
    background: var(--color-brand-primary);
    color: white;
}
`;

    ensureDir(path.join(docsDir, 'source', '_static'));
    fs.writeFileSync(path.join(docsDir, 'source', '_static', 'custom.css'), customCss);

    // Custom JS
    const customJs = `// Custom JavaScript for ${projectName} documentation

document.addEventListener('DOMContentLoaded', function() {
    // Add copy buttons to code blocks (if not using sphinx_copybutton)
    document.querySelectorAll('.highlight pre').forEach(function(pre) {
        if (!pre.querySelector('.copy-button')) {
            const button = document.createElement('button');
            button.className = 'copy-button';
            button.textContent = 'Copy';
            button.style.cssText = 'position: absolute; top: 0.5rem; right: 0.5rem; padding: 0.25rem 0.5rem; background: var(--color-brand-primary); color: white; border: none; border-radius: 3px; cursor: pointer; font-size: 0.8rem;';
            button.addEventListener('click', function() {
                const code = pre.querySelector('code').textContent;
                navigator.clipboard.writeText(code);
                button.textContent = 'Copied!';
                setTimeout(() => button.textContent = 'Copy', 2000);
            });
            pre.style.position = 'relative';
            pre.appendChild(button);
        }
    });

    // Add keyboard shortcuts
    document.addEventListener('keydown', function(e) {
        // '/' to focus search
        if (e.key === '/' && !e.target.matches('input, textarea')) {
            e.preventDefault();
            const searchInput = document.querySelector('.wy-form input');
            if (searchInput) searchInput.focus();
        }
    });

    // Highlight current section in sidebar
    const currentUrl = window.location.pathname;
    document.querySelectorAll('.wy-menu-vertical a').forEach(function(link) {
        if (link.getAttribute('href') === currentUrl) {
            link.classList.add('current');
        }
    });
});
`;

    fs.writeFileSync(path.join(docsDir, 'source', '_static', 'custom.js'), customJs);

    // Makefile for Sphinx
    const makefile = `# Makefile for Sphinx documentation

SPHINXOPTS    =
SPHINXBUILD   = sphinx-build
SOURCEDIR     = source
BUILDDIR      = _build

.PHONY: help Makefile

help:
	@\$(SPHINXBUILD) -M help \$(SOURCEDIR) \$(BUILDDIR) \$(SPHINXOPTS) \$(O)

html:
	\$(SPHINXBUILD) -M html \$(SOURCEDIR) \$(BUILDDIR) \$(SPHINXOPTS) \$(O)

livehtml:
	sphinx-autobuild \$(SOURCEDIR) \$(BUILDDIR)/html \$(SPHINXOPTS) \$(O)

clean:
	rm -rf \$(BUILDDIR)/*

linkcheck:
	\$(SPHINXBUILD) -M linkcheck \$(SOURCEDIR) \$(BUILDDIR) \$(SPHINXOPTS) \$(O)

doctest:
	\$(SPHINXBUILD) -M doctest \$(SOURCEDIR) \$(BUILDDIR) \$(SPHINXOPTS) \$(O)

coverage:
	\$(SPHINXBUILD) -M coverage \$(SOURCEDIR) \$(BUILDDIR) \$(SPHINXOPTS) \$(O)
`;

    fs.writeFileSync(path.join(docsDir, 'Makefile'), makefile);

    // make.bat for Windows
    const makeBat = `@echo off

REM Makefile for Sphinx documentation (Windows)

if "%1" == "" goto help

set SPHINXBUILD=sphinx-build
set SOURCEDIR=source
set BUILDDIR=_build
set SPHINXOPTS=%2 %3 %4 %5 %6 %7 %8 %9

%SPHINXBUILD% -M %1 %SOURCEDIR% %BUILDDIR% %SPHINXOPTS%
goto end

:help
%SPHINXBUILD% -M help %SOURCEDIR% %BUILDDIR% %SPHINXOPTS%
goto end

:end
`;

    fs.writeFileSync(path.join(docsDir, 'make.bat'), makeBat);

    // requirements.txt
    const requirements = `sphinx>=7.0
furo>=2023.0
myst-parser>=2.0
sphinx-copybutton>=0.5
sphinx-design>=0.6
sphinx-autobuild>=2023.0
`;

    fs.writeFileSync(path.join(docsDir, 'requirements.txt'), requirements);

    console.log(`Generated Sphinx structure in ${docsDir}/`);
}

function generateAll() {
    const projectName = process.argv[2] || 'my-project';
    const description = process.argv[3] || 'A rustOS project';
    const language = process.argv[4] || 'rust';

    console.log(`Generating documentation for ${projectName} (${language})...`);

    if (language === 'rust') {
        generateMdBook(projectName, description);
    } else {
        generateSphinx(projectName, description, language);
    }

    console.log('Documentation generation complete!');
}

if (require.main === module) {
    generateAll();
}

module.exports = {
    generateMdBook,
    generateSphinx
};