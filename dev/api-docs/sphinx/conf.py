# rustOS Sphinx API Documentation Configuration
# Generates API reference documentation from source code

import os
import sys
from datetime import datetime

# Add source directories to path
sys.path.insert(0, os.path.abspath('../../../src'))
sys.path.insert(0, os.path.abspath('../../../include'))

# -- Project information -----------------------------------------------------
project = 'rustOS API Reference'
author = 'rustOS Team'
copyright = f'{datetime.now().year}, {author}'
version = '0.1.0'
release = '0.1.0'

# -- General configuration ---------------------------------------------------
extensions = [
    'sphinx.ext.autodoc',
    'sphinx.ext.autosummary',
    'sphinx.ext.intersphinx',
    'sphinx.ext.viewcode',
    'sphinx.ext.napoleon',
    'sphinx.ext.todo',
    'sphinx.ext.coverage',
    'sphinx.ext.mathjax',
    'sphinx.ext.ifconfig',
    'sphinx.ext.githubpages',
    'sphinx.ext.graphviz',
    'sphinx.ext.inheritance_diagram',
    'sphinx_rtd_theme',
    'myst_parser',
    'sphinx_design',
    'sphinx_copybutton',
    'sphinx_tabs.tabs',
    'sphinxcontrib.mermaid',
    'sphinxcontrib.katex',
    'sphinxcontrib.programoutput',
    'breathe',
    'exhale',
]

# Breathe configuration for Doxygen XML
breathe_projects = {
    "rustos": "../../output/doxygen/xml/",
}
breathe_default_project = "rustos"
breathe_default_members = ('members', 'undoc-members', 'private-members')
breathe_domain_by_extension = {
    "h": "c",
    "c": "c",
    "hpp": "cpp",
    "cpp": "cpp",
}
breathe_separate_member_pages = True

# Exhale configuration for C/C++ API
exhale_args = {
    "containmentFolder":     "./api/cpp",
    "rootFileName":          "library_root.rst",
    "rootFileTitle":         "C/C++ API Reference",
    "doxygenStripFromPath":  "../../",
    "createTreeView":        True,
    "exhaleExecutesDoxygen": False,
    "exhaleDoxygenStdin":    "INPUT = ../../src ../../include",
    "listingVisibility":     "private",
    "fullApiSubSectionTitle": "Full API Reference",
    "pageLevelConfigMeta":   ":github_url: https://github.com/rustos/rustos",
    "afterTitleDescription": "C/C++ API reference for rustOS components including XBPS, runit, niri, and waybar integrations.",
}

# MyST parser configuration
myst_enable_extensions = [
    'colon_fence',
    'deflist',
    'dollarmath',
    'amsmath',
    'html_admonition',
    'html_image',
    'linkify',
    'replacements',
    'smartquotes',
    'substitution',
    'tasklist',
]
myst_heading_anchors = 3
myst_footnote_transition = True

# Templates
templates_path = ['_templates']
exclude_patterns = ['_build', 'Thumbs.db', '.DS_Store', '**.ipynb_checkpoints']

# Source files
source_suffix = {
    '.rst': 'restructuredtext',
    '.md': 'markdown',
}
master_doc = 'index'

# Language
language = 'en'
locale_dirs = ['locale/']
gettext_compact = False

# -- Options for HTML output -------------------------------------------------
html_theme = 'sphinx_rtd_theme'
html_theme_options = {
    'logo_only': True,
    'display_version': True,
    'prev_next_buttons_location': 'bottom',
    'style_external_links': True,
    'style_nav_header_background': '#1a1a2e',
    'collapse_navigation': True,
    'sticky_navigation': True,
    'navigation_depth': 4,
    'includehidden': True,
    'titles_only': False,
    'flyout_display': 'attached',
}
html_logo = '_static/logo.svg'
html_favicon = '_static/favicon.ico'
html_static_path = ['_static']
html_css_files = ['custom.css']
html_js_files = ['custom.js']
html_context = {
    'display_github': True,
    'github_user': 'rustos',
    'github_repo': 'rustos',
    'github_version': 'main',
    'conf_py_path': '/docs/api/sphinx/',
}
html_sidebars = {
    '**': [
        'globaltoc.html',
        'relations.html',
        'sourcelink.html',
        'searchbox.html',
    ]
}
html_show_sourcelink = True
html_show_sphinx = False
html_show_copyright = True
html_last_updated_fmt = '%Y-%m-%d'

# -- Options for LaTeX/PDF output -------------------------------------------
latex_engine = 'xelatex'
latex_elements = {
    'papersize': 'a4paper',
    'pointsize': '11pt',
    'preamble': r'''
\usepackage{fontspec}
\setmainfont{DejaVu Sans}
\setsansfont{DejaVu Sans}
\setmonofont{JetBrains Mono}
\usepackage{unicode-math}
\setmathfont{STIX Two Math}
''',
    'figure_align': 'htbp',
    'fncychap': r'\usepackage[Bjornstrup]{fncychap}',
    'sphinxsetup': 'hmargin={30mm,20mm}, vmargin={25mm,25mm}, marginpar=5mm',
}
latex_documents = [
    (master_doc, 'rustos-api.tex', 'rustOS API Reference', author, 'manual'),
]
latex_logo = '_static/logo.pdf'
latex_show_pagerefs = True
latex_show_urls = 'footnote'

# -- Options for EPUB output -------------------------------------------------
epub_title = project
epub_author = author
epub_publisher = author
epub_copyright = copyright
epub_language = 'en'
epub_scheme = 'URL'
epub_identifier = 'https://github.com/rustos/rustos'
epub_uid = 'rustos-api'
epub_cover = ('_static/cover.jpg', '')
epub_exclude_files = ['search.html']
epub_tocdepth = 3

# -- Extension configuration -------------------------------------------------

# autodoc
autodoc_default_options = {
    'members': True,
    'member-order': 'bysource',
    'special-members': '__init__',
    'undoc-members': True,
    'exclude-members': '__weakref__',
    'show-inheritance': True,
}
autodoc_typehints = 'description'
autodoc_typehints_format = 'short'
autodoc_mock_imports = ['xbps', 'runit', 'niri', 'waybar']

# autosummary
autosummary_generate = True
autosummary_imported_members = True

# intersphinx
intersphinx_mapping = {
    'python': ('https://docs.python.org/3', None),
    'rust': ('https://doc.rust-lang.org', None),
    'cargo': ('https://doc.rust-lang.org/cargo', None),
    'rustos': ('https://docs.rustos.org', None),
}

# napoleon
napoleon_google_docstring = True
napoleon_numpy_docstring = True
napoleon_include_init_with_doc = True
napoleon_include_private_with_doc = True
napoleon_include_special_with_doc = True
napoleon_use_admonition_for_examples = True
napoleon_use_admonition_for_notes = True
napoleon_use_admonition_for_references = True
napoleon_use_ivar = True
napoleon_use_param = True
napoleon_use_rtype = True
napoleon_preprocess_types = True
napoleon_type_aliases = None
napoleon_attr_annotations = True

# todo
todo_include_todos = True
todo_emit_warnings = True

# graphviz
graphviz_output_format = 'svg'
inheritance_graph_attrs = dict(rankdir="TB", size='""')

# mermaid
mermaid_version = '10.6.1'
mermaid_init_js = 'mermaid.initialize({startOnLoad:true, theme:"dark", securityLevel:"loose"});'
mermaid_params = ['--theme', 'dark', '--backgroundColor', 'transparent']

# katex
katex_options = r'''
{
    delimiters: [
        {left: '$$', right: '$$', display: true},
        {left: '$', right: '$', display: false},
        {left: '\\(', right: '\\)', display: false},
        {left: '\\[', right: '\\]', display: true}
    ],
    throwOnError: false,
    errorColor: '#cc0000',
    macros: {
        "\\R": "\\mathbb{R}",
        "\\C": "\\mathbb{C}",
        "\\Z": "\\mathbb{Z}",
        "\\N": "\\mathbb{N}",
    }
}
'''

# copybutton
copybutton_prompt_text = r'>>> |\.\.\. |\$ |# '
copybutton_prompt_is_regexp = True
copybutton_only_copy_prompt_lines = True
copybutton_remove_prompts = True

# tabs
sphinx_tabs_disable_tab_closing = True
sphinx_tabs_disable_css_loading = False

# -- Custom configuration ----------------------------------------------------

# Version info
html_baseurl = 'https://docs.rustos.org/api/'

# Sitemap
html_extra_options = {
    'sitemap': {
        'changefreq': 'weekly',
        'priority': 0.8,
    }
}

# Redirects
html_extra_path = ['_redirects']

# Robots.txt
html_extra_options['robots'] = 'User-agent: *\nAllow: /\nSitemap: https://docs.rustos.org/sitemap.xml'