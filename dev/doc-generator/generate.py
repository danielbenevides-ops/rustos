#!/usr/bin/env python3
"""
rustOS Documentation Generator
Generates documentation using mdBook and Sphinx
"""

import argparse
import subprocess
import sys
import os
from pathlib import Path
from typing import List, Optional


class DocGenerator:
    def __init__(self, root_dir: Path):
        self.root_dir = root_dir
        self.mdbook_dir = root_dir / 'mdbook'
        self.sphinx_dir = root_dir / 'sphinx'
        self.output_dir = root_dir / 'output'

    def run_command(self, cmd: List[str], cwd: Optional[Path] = None) -> subprocess.CompletedProcess:
        """Run a command and return the result."""
        print(f"Running: {' '.join(cmd)}")
        result = subprocess.run(cmd, cwd=cwd or self.root_dir, capture_output=True, text=True)
        if result.stdout:
            print(result.stdout)
        if result.stderr:
            print(result.stderr, file=sys.stderr)
        return result

    def check_tool(self, tool: str, install_cmd: str) -> bool:
        """Check if a tool is installed."""
        result = self.run_command(['which', tool])
        if result.returncode != 0:
            print(f"{tool} not found. Install with: {install_cmd}")
            return False
        return True

    def generate_mdbook(self, serve: bool = False, open_browser: bool = False) -> bool:
        """Generate documentation with mdBook."""
        print("\n📚 Generating mdBook documentation...")

        if not self.check_tool('mdbook', 'cargo install mdbook'):
            return False

        # Check for theme
        theme_dir = self.mdbook_dir / 'theme' / 'rustos'
        if not theme_dir.exists():
            print(f"Theme not found at {theme_dir}")
            return False

        cmd = ['mdbook', 'build']
        if serve:
            cmd = ['mdbook', 'serve']
            if open_browser:
                cmd.append('--open')

        result = self.run_command(cmd, cwd=self.mdbook_dir)
        return result.returncode == 0

    def generate_sphinx(self, builder: str = 'html', clean: bool = False) -> bool:
        """Generate documentation with Sphinx."""
        print("\n📖 Generating Sphinx documentation...")

        if not self.check_tool('sphinx-build', 'pip install sphinx sphinx-rtd-theme myst-parser sphinx-design sphinx-copybutton sphinx-tabs sphinxcontrib-mermaid sphinxcontrib-katex sphinxcontrib-programoutput'):
            return False

        output_dir = self.output_dir / 'sphinx' / builder
        output_dir.mkdir(parents=True, exist_ok=True)

        cmd = ['sphinx-build', '-b', builder, '-d', str(output_dir / '.doctrees'), str(self.sphinx_dir), str(output_dir)]
        if clean:
            cmd.insert(1, '-E')

        result = self.run_command(cmd, cwd=self.root_dir)
        return result.returncode == 0

    def generate_rustdoc(self, open_browser: bool = False) -> bool:
        """Generate Rust API documentation."""
        print("\n🦀 Generating Rust API documentation...")

        if not self.check_tool('cargo', 'Install Rust from https://rustup.rs'):
            return False

        # Find Cargo.toml
        cargo_toml = self.root_dir.parent.parent / 'Cargo.toml'
        if not cargo_toml.exists():
            cargo_toml = self.root_dir / 'Cargo.toml'

        if not cargo_toml.exists():
            print("No Cargo.toml found")
            return False

        cmd = ['cargo', 'doc', '--all-features', '--no-deps', '--document-private-items']
        result = self.run_command(cmd, cwd=cargo_toml.parent)

        if result.returncode == 0 and open_browser:
            doc_dir = cargo_toml.parent / 'target' / 'doc'
            index = doc_dir / 'index.html'
            if index.exists():
                import webbrowser
                webbrowser.open(f'file://{index.absolute()}')

        return result.returncode == 0

    def generate_doxygen(self) -> bool:
        """Generate C/C++ API documentation with Doxygen."""
        print("\n📘 Generating Doxygen documentation...")

        if not self.check_tool('doxygen', 'apt-get install doxygen graphviz'):
            return False

        # Check for Doxyfile
        doxyfile = self.root_dir / 'Doxyfile'
        if not doxyfile.exists():
            print("Creating default Doxyfile...")
            self.create_doxyfile(doxyfile)

        output_dir = self.output_dir / 'doxygen'
        output_dir.mkdir(parents=True, exist_ok=True)

        cmd = ['doxygen', str(doxyfile)]
        result = self.run_command(cmd, cwd=self.root_dir)
        return result.returncode == 0

    def create_doxyfile(self, path: Path):
        """Create a default Doxyfile."""
        content = f"""# Doxyfile for rustOS C/C++ API documentation
PROJECT_NAME           = "rustOS"
PROJECT_NUMBER         = "0.1.0"
PROJECT_BRIEF          = "rustOS C/C++ API Reference"
OUTPUT_DIRECTORY       = {self.output_dir / 'doxygen'}
CREATE_SUBDIRS         = NO
ALLOW_UNICODE_NAMES    = YES
OUTPUT_LANGUAGE        = English
BRIEF_MEMBER_DESC      = YES
REPEAT_BRIEF           = YES
ALWAYS_DETAILED_SEC    = NO
INLINE_INHERITED_MEMB  = NO
FULL_PATH_NAMES        = YES
STRIP_FROM_PATH        = {self.root_dir.parent.parent}
SHORT_NAMES            = NO
JAVADOC_AUTOBRIEF      = YES
QT_AUTOBRIEF           = NO
MULTILINE_CPP_IS_BRIEF = NO
INHERIT_DOCS           = YES
SEPARATE_MEMBER_PAGES  = NO
TAB_SIZE               = 4
ALIASES                =
OPTIMIZE_OUTPUT_FOR_C  = YES
OPTIMIZE_OUTPUT_JAVA   = NO
OPTIMIZE_FOR_FORTRAN   = NO
OPTIMIZE_OUTPUT_VHDL   = NO
EXTENSION_MAPPING      =
MARKDOWN_SUPPORT       = YES
AUTOLINK_SUPPORT       = YES
BUILTIN_STL_SUPPORT    = YES
CPP_CLI_SUPPORT        = NO
SIP_SUPPORT            = NO
IDL_PROPERTY_SUPPORT   = YES
DISTRIBUTE_GROUP_DOC   = NO
GROUP_NESTED_COMPOUNDS = NO
SUBGROUPING            = YES
INLINE_GROUPED_CLASSES = NO
INLINE_SIMPLE_STRUCTS  = NO
TYPEDEF_HIDES_STRUCT   = NO
LOOKUP_CACHE_SIZE      = 0
EXTRACT_ALL            = YES
EXTRACT_PRIVATE        = YES
EXTRACT_PRIV_VIRTUAL   = YES
EXTRACT_PACKAGE        = YES
EXTRACT_STATIC         = YES
EXTRACT_LOCAL_CLASSES  = YES
EXTRACT_LOCAL_METHODS  = YES
EXTRACT_ANON_NSPACES   = NO
HIDE_UNDOC_MEMBERS     = NO
HIDE_UNDOC_CLASSES     = NO
HIDE_FRIEND_COMPOUNDS  = NO
HIDE_IN_BODY_DOCS      = NO
INTERNAL_DOCS          = NO
CASE_SENSE_NAMES       = YES
HIDE_SCOPE_NAMES       = NO
HIDE_COMPOUND_REFERENCE= NO
SHOW_INCLUDE_FILES     = YES
SHOW_GROUPED_MEMB_INC  = NO
FORCE_LOCAL_INCLUDES   = NO
INLINE_INFO            = YES
SORT_MEMBER_DOCS       = YES
SORT_BRIEF_DOCS        = NO
SORT_MEMBERS_CTORS_1ST = NO
SORT_GROUP_NAMES       = NO
SORT_BY_SCOPE_NAME     = NO
STRICT_PROTO_MATCHING  = NO
GENERATE_TODOLIST      = YES
GENERATE_TESTLIST      = YES
GENERATE_BUGLIST       = YES
GENERATE_DEPRECATEDLIST= YES
ENABLED_SECTIONS       =
MAX_INITIALIZER_LINES  = 30
SHOW_USED_FILES        = YES
SHOW_FILES             = YES
SHOW_NAMESPACES        = YES
FILE_VERSION_FILTER    =
LAYOUT_FILE            =
CITE_BIB_FILES         =
QUIET                  = NO
WARNINGS               = YES
WARN_IF_UNDOCUMENTED   = YES
WARN_IF_DOC_ERROR      = YES
WARN_NO_PARAMDOC       = YES
WARN_AS_ERROR          = NO
WARN_FORMAT            = "$file:$line: $text"
WARN_LOGFILE           =
INPUT                  = {self.root_dir.parent.parent}/src
INPUT_ENCODING         = UTF-8
FILE_PATTERNS          = *.c *.h *.cpp *.hpp *.cc *.cxx
RECURSIVE              = YES
EXCLUDE                = {self.root_dir.parent.parent}/target {self.root_dir.parent.parent}/build {self.root_dir.parent.parent}/hostdir
EXCLUDE_SYMLINKS       = NO
EXCLUDE_PATTERNS       = */test* */tests*
EXCLUDE_SYMBOLS        =
EXAMPLE_PATH           =
EXAMPLE_PATTERNS       = *
EXAMPLE_RECURSIVE      = NO
IMAGE_PATH             =
INPUT_FILTER           =
FILTER_PATTERNS        =
FILTER_SOURCE_FILES    = NO
FILTER_SOURCE_PATTERNS =
USE_MDFILE_AS_MAINPAGE =
SOURCE_BROWSER         = YES
INLINE_SOURCES         = NO
STRIP_CODE_COMMENTS    = YES
REFERENCED_BY_RELATION = YES
REFERENCES_RELATION    = YES
REFERENCES_LINK_SOURCE = YES
SOURCE_TOOLTIPS        = YES
USE_HTAGS              = NO
VERBATIM_HEADERS       = YES
ALPHABETICAL_INDEX     = YES
COLS_IN_ALPHA_INDEX    = 5
IGNORE_PREFIX          =
GENERATE_HTML          = YES
HTML_OUTPUT            = html
HTML_FILE_EXTENSION    = .html
HTML_HEADER            =
HTML_FOOTER            =
HTML_STYLESHEET        =
HTML_EXTRA_STYLESHEET  =
HTML_EXTRA_FILES       =
HTML_COLORSTYLE_HUE    = 220
HTML_COLORSTYLE_SAT    = 100
HTML_COLORSTYLE_GAMMA  = 80
HTML_TIMESTAMP         = YES
HTML_DYNAMIC_SECTIONS  = YES
HTML_INDEX_NUM_ENTRIES = 100
GENERATE_DOCSET        = NO
DOCSET_FEEDNAME        = "rustOS API"
DOCSET_BUNDLE_ID       = org.rustos.api
DOCSET_PUBLISHER_ID    = org.rustos
DOCSET_PUBLISHER_NAME  = rustOS Team
GENERATE_HTMLHELP      = NO
CHM_FILE               =
HHC_LOCATION           =
GENERATE_CHI           = NO
BINARY_TOC             = NO
TOC_EXPAND             = NO
GENERATE_QHP           = NO
QCH_FILE               =
QHP_NAMESPACE          = org.rustos.api
QHP_VIRTUAL_FOLDER     = doc
QHP_CUST_FILTER_NAME   =
QHP_CUST_FILTER_ATTRS  =
QHP_SECT_FILTER_NAME   =
QHP_SECT_FILTER_ATTRS  =
GENERATE_ECLIPSEHELP   = NO
ECLIPSE_DOC_ID         = org.rustos.api
DISABLE_INDEX          = NO
GENERATE_TREEVIEW      = YES
ENUM_VALUES_PER_LINE   = 4
TREEVIEW_WIDTH         = 250
EXT_LINKS_IN_WINDOW    = NO
FORMULA_FONTSIZE       = 10
FORMULA_TRANSPARENT    = YES
USE_MATHJAX            = NO
MATHJAX_FORMAT         = HTML-CSS
MATHJAX_RELPATH        = http://cdn.mathjax.org/mathjax/latest
MATHJAX_EXTENSIONS     =
MATHJAX_CODEFILE       =
SEARCHENGINE           = YES
SERVER_BASED_SEARCH    = NO
EXTERNAL_SEARCH        = NO
SEARCHENGINE_URL       =
SEARCHDATA_FILE        = searchdata.xml
EXTERNAL_SEARCH_ID     =
EXTRA_SEARCH_MAPPINGS  =
GENERATE_LATEX         = YES
LATEX_OUTPUT           = latex
LATEX_CMD_NAME         = latex
MAKEINDEX_CMD_NAME     = makeindex
COMPACT_LATEX          = NO
PAPER_TYPE             = a4
EXTRA_PACKAGES         =
LATEX_HEADER           =
LATEX_FOOTER           =
LATEX_EXTRA_STYLESHEET =
LATEX_EXTRA_FILES      =
PDF_HYPERLINKS         = YES
USE_PDFLATEX           = YES
LATEX_BATCHMODE        = NO
LATEX_HIDE_INDICES     = NO
LATEX_SOURCE_CODE      = NO
LATEX_BIB_STYLE        = plain
LATEX_TIMESTAMP        = NO
GENERATE_RTF           = NO
RTF_OUTPUT             = rtf
COMPACT_RTF            = NO
RTF_HYPERLINKS         = YES
GENERATE_MAN           = NO
MAN_OUTPUT             = man
MAN_EXTENSION          = .3
MAN_SUBDIR             =
MAN_LINKS              = NO
GENERATE_XML           = NO
XML_OUTPUT             = xml
XML_PROGRAMLISTING     = YES
GENERATE_DOCBOOK       = NO
DOCBOOK_OUTPUT         = docbook
GENERATE_AUTOGEN_DEF   = NO
GENERATE_PERLMOD       = NO
PERLMOD_OUTPUT         =
PERLMOD_PRETTY         = YES
PERLMOD_MAKEVAR_PREFIX =
ENABLE_PREPROCESSING   = YES
MACRO_EXPANSION        = NO
EXPAND_ONLY_PREDEF     = NO
SEARCH_INCLUDES        = YES
INCLUDE_PATH           =
INCLUDE_FILE_PATTERNS  =
PREDEFINED             =
EXPAND_AS_DEFINED      =
SKIP_FUNCTION_MACROS   = YES
TAGFILES               =
GENERATE_TAGFILE       =
ALLEXTERNALS           = NO
EXTERNAL_GROUPS        = YES
EXTERNAL_PAGES         = YES
PERL_PATH              = /usr/bin/perl
CLASS_DIAGRAMS         = YES
MSCGEN_PATH            =
DIA_PATH               =
HIDE_UNDOC_RELATIONS   = YES
HAVE_DOT               = YES
DOT_NUM_THREADS        = 0
DOT_FONTNAME           = Helvetica
DOT_FONTSIZE           = 10
DOT_FONTPATH           =
CLASS_GRAPH            = YES
COLLABORATION_GRAPH    = YES
GROUP_GRAPHS           = YES
UML_LOOK               = NO
UML_LIMIT_NUM_FIELDS   = 10
TEMPLATE_RELATIONS     = NO
INCLUDE_GRAPH          = YES
INCLUDED_BY_GRAPH      = YES
CALL_GRAPH             = YES
CALLER_GRAPH           = YES
GRAPHICAL_HIERARCHY    = YES
DIRECTORY_GRAPH        = YES
DOT_IMAGE_FORMAT       = svg
INTERACTIVE_SVG        = YES
DOT_PATH               =
DOTFILE_DIRS           =
MSCFILE_DIRS           =
DIAFILE_DIRS           =
PLANTUML_JAR_PATH      =
PLANTUML_CFG_FILE      =
PLANTUML_INCLUDE_PATH  =
DOT_GRAPH_MAX_NODES    = 50
MAX_DOT_GRAPH_DEPTH    = 0
DOT_TRANSPARENT        = YES
DOT_MULTI_TARGETS      = NO
GENERATE_LEGEND        = YES
DOT_CLEANUP            = YES
"""
        path.write_text(content)

    def generate_all(self, serve: bool = False, open_browser: bool = False) -> bool:
        """Generate all documentation."""
        print("🚀 Generating all documentation...\n")

        results = []

        # Generate mdBook
        results.append(("mdBook", self.generate_mdbook(serve, open_browser)))

        # Generate Sphinx
        results.append(("Sphinx HTML", self.generate_sphinx('html')))
        results.append(("Sphinx PDF", self.generate_sphinx('latexpdf')))

        # Generate Rustdoc
        results.append(("Rustdoc", self.generate_rustdoc(open_browser)))

        # Generate Doxygen
        results.append(("Doxygen", self.generate_doxygen()))

        # Summary
        print("\n" + "=" * 50)
        print("Documentation Generation Summary")
        print("=" * 50)
        all_ok = True
        for name, ok in results:
            status = "✅" if ok else "❌"
            print(f"  {status} {name}")
            if not ok:
                all_ok = False

        if all_ok:
            print("\n✅ All documentation generated successfully!")
            print(f"Output directory: {self.output_dir}")
        else:
            print("\n❌ Some documentation generation failed")

        return all_ok


def main():
    parser = argparse.ArgumentParser(description='rustOS Documentation Generator')
    parser.add_argument('--mdbook', action='store_true', help='Generate mdBook documentation')
    parser.add_argument('--sphinx', action='store_true', help='Generate Sphinx documentation')
    parser.add_argument('--rustdoc', action='store_true', help='Generate Rust API documentation')
    parser.add_argument('--doxygen', action='store_true', help='Generate C/C++ API documentation')
    parser.add_argument('--all', action='store_true', help='Generate all documentation')
    parser.add_argument('--serve', action='store_true', help='Serve mdBook documentation')
    parser.add_argument('--open', action='store_true', help='Open in browser after generation')
    parser.add_argument('--clean', action='store_true', help='Clean build before generating')

    args = parser.parse_args()

    # Default to all if no specific option
    if not any([args.mdbook, args.sphinx, args.rustdoc, args.doxygen, args.all]):
        args.all = True

    root_dir = Path(__file__).parent
    generator = DocGenerator(root_dir)

    if args.clean:
        import shutil
        output_dir = root_dir / 'output'
        if output_dir.exists():
            shutil.rmtree(output_dir)
        print("Cleaned output directory")

    if args.all:
        success = generator.generate_all(args.serve, args.open)
    else:
        success = True
        if args.mdbook:
            success &= generator.generate_mdbook(args.serve, args.open)
        if args.sphinx:
            success &= generator.generate_sphinx('html')
            success &= generator.generate_sphinx('latexpdf')
        if args.rustdoc:
            success &= generator.generate_rustdoc(args.open)
        if args.doxygen:
            success &= generator.generate_doxygen()

    sys.exit(0 if success else 1)


if __name__ == '__main__':
    main()