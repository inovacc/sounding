//! The files a new project starts with: README, AGENTS.md (the brief, for the agent that opens it next) with a thin
//! CLAUDE.md, the BSD 3-Clause licence, `.gitignore`, and for Rust and Go a skeleton that builds and the CI that
//! checks it on Windows. For the other stacks the official generator makes the skeleton (`AGENTS.md` names it as the
//! first task); no file is written that would claim a build which does not exist yet.

use crate::{Brief, Kind, Stack};

/// What the files need besides the brief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// The licence holder: the person's `git config user.name`.
    pub owner: String,
    pub year: i32,
    /// Now, RFC 3339 UTC, for the revision tag of AGENTS.md.
    pub now: String,
    /// The local Go toolchain's version (`go env GOVERSION` without `go`), when Go is installed.
    pub go_version: Option<String>,
}

/// The files of the new project, as (path relative to its folder, content), in the order they are listed.
#[must_use]
pub fn files(brief: &Brief, ctx: &Context) -> Vec<(String, String)> {
    let mut out = vec![
        ("README.md".to_owned(), readme(brief)),
        ("AGENTS.md".to_owned(), agents(brief, ctx)),
        ("CLAUDE.md".to_owned(), "@AGENTS.md\n".to_owned()),
        ("LICENSE".to_owned(), license(ctx)),
        (".gitignore".to_owned(), gitignore(brief.stack).to_owned()),
    ];
    match brief.stack {
        Stack::Rust => {
            out.push(("Cargo.toml".to_owned(), cargo_toml(brief)));
            if brief.kind.is_program() {
                out.push(("src/main.rs".to_owned(), rust_main(brief)));
            } else {
                out.push(("src/lib.rs".to_owned(), rust_lib(brief)));
            }
            out.push((".github/workflows/ci.yml".to_owned(), ci_rust().to_owned()));
        }
        Stack::Go => {
            out.push(("go.mod".to_owned(), go_mod(brief, ctx)));
            let pkg = go_package(&brief.name);
            if brief.kind.is_program() {
                out.push(("main.go".to_owned(), go_main(brief)));
            } else {
                out.push((format!("{pkg}.go"), go_lib(brief, &pkg)));
                out.push((format!("{pkg}_test.go"), go_lib_test(&pkg)));
            }
            out.push((".github/workflows/ci.yml".to_owned(), ci_go(ctx)));
        }
        _ => {}
    }
    out
}

fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Cli => "a command-line program",
        Kind::Library => "a library",
        Kind::Service => "a long-running service",
        Kind::Desktop => "a desktop application",
    }
}

fn build_commands(brief: &Brief) -> String {
    match brief.stack {
        Stack::Rust if brief.kind.is_program() => {
            "```powershell\ncargo build\ncargo test\ncargo run\n```\n".to_owned()
        }
        Stack::Rust => "```powershell\ncargo build\ncargo test\n```\n".to_owned(),
        Stack::Go if brief.kind.is_program() => {
            "```powershell\ngo vet ./...\ngo test ./...\ngo run .\n```\n".to_owned()
        }
        Stack::Go => "```powershell\ngo vet ./...\ngo test ./...\n```\n".to_owned(),
        s => format!(
            "Not set up yet: the skeleton comes from the official {} generator (see AGENTS.md, First task).\n",
            s.as_str()
        ),
    }
}

fn generator(stack: Stack) -> &'static str {
    match stack {
        Stack::Tauri => "create-tauri-app (Tauri v2)",
        Stack::Node => {
            "the package manager's init (`pnpm init` / `npm init`) or the framework's own creator"
        }
        Stack::Python => "`uv init` (or the project's chosen tool)",
        Stack::Java => "`gradle init`",
        Stack::Dotnet => "`dotnet new`",
        Stack::Rust | Stack::Go | Stack::Other => "the stack's own tool",
    }
}

fn readme(b: &Brief) -> String {
    let mut s = format!("# {}\n\n{}\n\n", b.name, b.about.trim());
    if !b.why.trim().is_empty() {
        s.push_str(&format!("## Why\n\n{}\n\n", b.why.trim()));
    }
    if !b.users.trim().is_empty() {
        s.push_str(&format!("## Who it is for\n\n{}\n\n", b.users.trim()));
    }
    s.push_str(&format!(
        "## Build\n\n{} — {}.\n\n{}\n## License\n\nBSD 3-Clause, see [LICENSE](LICENSE).\n",
        b.stack.as_str(),
        kind_words(b.kind),
        build_commands(b)
    ));
    s
}

fn agents(b: &Brief, ctx: &Context) -> String {
    let mut s = format!(
        "# AGENTS.md — {name}\n<!-- rev:001 (RFC 3339) {now} -->\n\n{about}\n\n## Why it exists\n\n{why}\n\n## Who uses it\n\n{users}\n\n## What it is\n\n- Stack: {stack}\n- Build output: {kind}\n- Repository: github.com/{org}/{name} ({vis})\n",
        name = b.name,
        now = ctx.now,
        about = b.about.trim(),
        why = or_unsaid(&b.why),
        users = or_unsaid(&b.users),
        stack = b.stack.as_str(),
        kind = kind_words(b.kind),
        org = b.org,
        vis = if b.private { "private" } else { "public" },
    );
    if !b.notes.is_empty() {
        s.push_str("\n## Said in the brief\n\n");
        for n in &b.notes {
            s.push_str(&format!("- {}\n", n.trim()));
        }
    }
    s.push_str(&format!("\n## Build, test, run\n\n{}", build_commands(b)));
    s.push_str("\n## First task\n\n");
    match b.stack {
        Stack::Rust | Stack::Go => s.push_str(
            "The skeleton builds and CI checks it on Windows. Make the first real path work end to end on real input, \
             then widen from there.\n",
        ),
        stack => s.push_str(&format!(
            "Generate the skeleton with {} in this folder, keeping README.md, AGENTS.md, CLAUDE.md, LICENSE and \
             .gitignore; then add `.github/workflows/ci.yml` (runs-on: windows-latest) that builds and tests it, and \
             make the first real path work end to end.\n",
            generator(stack)
        )),
    }
    s.push_str(
        "\n## Rules\n\nThe operator's global rules apply (`~/.claude/CLAUDE.md`): Windows first, a working application \
         before scaffolding, only the operator declares a result green.\n",
    );
    s
}

fn or_unsaid(text: &str) -> &str {
    if text.trim().is_empty() {
        "Not said yet."
    } else {
        text.trim()
    }
}

fn license(ctx: &Context) -> String {
    format!(
        "BSD 3-Clause License\n\nCopyright (c) {year}, {owner}\n\nRedistribution and use in source and binary forms, with or without\nmodification, are permitted provided that the following conditions are met:\n\n1. Redistributions of source code must retain the above copyright notice, this\n   list of conditions and the following disclaimer.\n\n2. Redistributions in binary form must reproduce the above copyright notice,\n   this list of conditions and the following disclaimer in the documentation\n   and/or other materials provided with the distribution.\n\n3. Neither the name of the copyright holder nor the names of its\n   contributors may be used to endorse or promote products derived from\n   this software without specific prior written permission.\n\nTHIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\"\nAND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE\nIMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE\nDISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE\nFOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL\nDAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR\nSERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER\nCAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,\nOR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE\nOF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.\n",
        year = ctx.year,
        owner = ctx.owner
    )
}

fn gitignore(stack: Stack) -> &'static str {
    match stack {
        Stack::Rust => "/target\n.scripts/\n.env\n",
        Stack::Go => "/bin/\n*.exe\n*.test\ncoverage.out\n.scripts/\n.env\n",
        Stack::Tauri => "/target\nsrc-tauri/target\nnode_modules/\ndist/\n.scripts/\n.env\n",
        Stack::Node => "node_modules/\ndist/\ncoverage/\n.scripts/\n.env\n",
        Stack::Python => "__pycache__/\n*.pyc\n.venv/\ndist/\n.scripts/\n.env\n",
        Stack::Java => "build/\n.gradle/\ntarget/\n*.class\n.scripts/\n.env\n",
        Stack::Dotnet => "bin/\nobj/\n*.user\n.vs/\n.scripts/\n.env\n",
        Stack::Other => ".scripts/\n.env\n",
    }
}

/// A TOML basic string: quotes and backslashes escaped, one line.
fn toml_str(s: &str) -> String {
    let one = s.trim().replace(['\r', '\n'], " ");
    format!("\"{}\"", one.replace('\\', "\\\\").replace('"', "\\\""))
}

fn cargo_toml(b: &Brief) -> String {
    format!(
        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\nlicense = \"BSD-3-Clause\"\ndescription = {}\n\n[dependencies]\n",
        b.name,
        toml_str(&b.about)
    )
}

fn rust_main(b: &Brief) -> String {
    format!(
        "//! {}\n\nfn main() {{\n    println!(\"{}\");\n}}\n",
        b.about.trim(),
        b.name
    )
}

fn rust_lib(b: &Brief) -> String {
    format!(
        "//! {}\n\n/// The library's name; replace with its first real function.\n#[must_use]\npub fn name() -> &'static str {{\n    \"{}\"\n}}\n\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn it_has_a_name() {{\n        assert!(!super::name().is_empty());\n    }}\n}}\n",
        b.about.trim(),
        b.name
    )
}

/// A Go package name from a repository name: lowercase letters and digits only.
fn go_package(name: &str) -> String {
    let p: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    if p.starts_with(|c: char| c.is_ascii_digit()) {
        format!("p{p}")
    } else {
        p
    }
}

fn go_mod(b: &Brief, ctx: &Context) -> String {
    let mut s = format!("module github.com/{}/{}\n", b.org, b.name);
    if let Some(v) = &ctx.go_version {
        s.push_str(&format!("\ngo {v}\n"));
    }
    s
}

fn go_main(b: &Brief) -> String {
    format!(
        "// Command {name}: {about}\npackage main\n\nimport \"fmt\"\n\nfunc main() {{\n\tfmt.Println(\"{name}\")\n}}\n",
        name = b.name,
        about = b.about.trim()
    )
}

fn go_lib(b: &Brief, pkg: &str) -> String {
    format!(
        "// Package {pkg}: {about}\npackage {pkg}\n\n// Name is the library's name; replace it with its first real function.\nfunc Name() string {{ return \"{name}\" }}\n",
        about = b.about.trim(),
        name = b.name
    )
}

fn go_lib_test(pkg: &str) -> String {
    format!(
        "package {pkg}\n\nimport \"testing\"\n\nfunc TestName(t *testing.T) {{\n\tif Name() == \"\" {{\n\t\tt.Fatal(\"empty name\")\n\t}}\n}}\n"
    )
}

fn ci_rust() -> &'static str {
    "name: ci\non:\n  push:\n    branches: [main]\n  pull_request:\njobs:\n  build:\n    runs-on: windows-latest\n    steps:\n      - uses: actions/checkout@v4\n      - uses: dtolnay/rust-toolchain@stable\n        with:\n          components: rustfmt, clippy\n      - run: cargo fmt --all --check\n      - run: cargo clippy --all-targets -- -D warnings\n      - run: cargo test\n"
}

fn ci_go(ctx: &Context) -> String {
    let setup = if ctx.go_version.is_some() {
        "          go-version-file: go.mod\n"
    } else {
        "          go-version: stable\n"
    };
    format!(
        "name: ci\non:\n  push:\n    branches: [main]\n  pull_request:\njobs:\n  build:\n    runs-on: windows-latest\n    steps:\n      - uses: actions/checkout@v4\n      - uses: actions/setup-go@v5\n        with:\n{setup}      - run: go vet ./...\n      - run: go test ./...\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief(stack: Stack, kind: Kind) -> Brief {
        Brief {
            name: "deep-sea".into(),
            org: "acme".into(),
            about: "Maps the \"deep\" sea".into(),
            why: "Nobody knows where the fish are".into(),
            users: String::new(),
            stack,
            kind,
            notes: vec!["reads sonar files".into()],
            private: true,
        }
    }

    fn ctx() -> Context {
        Context {
            owner: "Jo Doe".into(),
            year: 2026,
            now: "2026-11-14T00:00:00Z".into(),
            go_version: Some("1.25.1".into()),
        }
    }

    fn names(f: &[(String, String)]) -> Vec<&str> {
        f.iter().map(|(p, _)| p.as_str()).collect()
    }

    fn get<'a>(f: &'a [(String, String)], p: &str) -> &'a str {
        &f.iter().find(|(n, _)| n == p).expect(p).1
    }

    #[test]
    fn a_rust_cli_gets_a_skeleton_that_builds_and_windows_ci() {
        let f = files(&brief(Stack::Rust, Kind::Cli), &ctx());
        assert_eq!(
            names(&f),
            [
                "README.md",
                "AGENTS.md",
                "CLAUDE.md",
                "LICENSE",
                ".gitignore",
                "Cargo.toml",
                "src/main.rs",
                ".github/workflows/ci.yml"
            ]
        );
        assert!(get(&f, "Cargo.toml").contains("description = \"Maps the \\\"deep\\\" sea\""));
        assert!(get(&f, "Cargo.toml").contains("publish = false"));
        assert!(get(&f, ".github/workflows/ci.yml").contains("windows-latest"));
        assert!(get(&f, "LICENSE").contains("Copyright (c) 2026, Jo Doe"));
        let a = get(&f, "AGENTS.md");
        assert!(a.contains("<!-- rev:001 (RFC 3339) 2026-11-14T00:00:00Z -->"));
        assert!(a.contains("- reads sonar files"));
        assert!(a.contains("Who uses it\n\nNot said yet."));
        assert_eq!(get(&f, "CLAUDE.md"), "@AGENTS.md\n");
    }

    #[test]
    fn a_go_library_gets_a_package_and_its_test() {
        let f = files(&brief(Stack::Go, Kind::Library), &ctx());
        assert!(names(&f).contains(&"deepsea.go"));
        assert!(names(&f).contains(&"deepsea_test.go"));
        assert_eq!(
            get(&f, "go.mod"),
            "module github.com/acme/deep-sea\n\ngo 1.25.1\n"
        );
        assert!(get(&f, ".github/workflows/ci.yml").contains("go-version-file: go.mod"));
    }

    #[test]
    fn a_stack_without_a_generated_skeleton_gets_no_build_files_and_names_its_generator() {
        let f = files(&brief(Stack::Tauri, Kind::Desktop), &ctx());
        assert_eq!(
            names(&f),
            [
                "README.md",
                "AGENTS.md",
                "CLAUDE.md",
                "LICENSE",
                ".gitignore"
            ]
        );
        assert!(get(&f, "AGENTS.md").contains("create-tauri-app"));
    }
}
