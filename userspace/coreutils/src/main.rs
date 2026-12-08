//! rustos-coreutils: Rust implementation of core utilities
//!
//! This is a port of uutils/coreutils for rustos userspace.
//! Provides essential Unix command-line utilities in pure Rust.

use std::env;
use std::process;

// Import all command modules
#[cfg(feature = "base64")]
mod cmd_base64;
#[cfg(feature = "basename")]
mod cmd_basename;
#[cfg(feature = "cat")]
mod cmd_cat;
#[cfg(feature = "chmod")]
mod cmd_chmod;
#[cfg(feature = "chown")]
mod cmd_chown;
#[cfg(feature = "cksum")]
mod cmd_cksum;
#[cfg(feature = "comm")]
mod cmd_comm;
#[cfg(feature = "cp")]
mod cmd_cp;
#[cfg(feature = "cut")]
mod cmd_cut;
#[cfg(feature = "date")]
mod cmd_date;
#[cfg(feature = "dd")]
mod cmd_dd;
#[cfg(feature = "df")]
mod cmd_df;
#[cfg(feature = "dir")]
mod cmd_dir;
#[cfg(feature = "dirname")]
mod cmd_dirname;
#[cfg(feature = "du")]
mod cmd_du;
#[cfg(feature = "echo")]
mod cmd_echo;
#[cfg(feature = "env")]
mod cmd_env;
#[cfg(feature = "expand")]
mod cmd_expand;
#[cfg(feature = "expr")]
mod cmd_expr;
#[cfg(feature = "factor")]
mod cmd_factor;
#[cfg(feature = "false")]
mod cmd_false;
#[cfg(feature = "fmt")]
mod cmd_fmt;
#[cfg(feature = "fold")]
mod cmd_fold;
#[cfg(feature = "head")]
mod cmd_head;
#[cfg(feature = "hostid")]
mod cmd_hostid;
#[cfg(feature = "id")]
mod cmd_id;
#[cfg(feature = "join")]
mod cmd_join;
#[cfg(feature = "link")]
mod cmd_link;
#[cfg(feature = "ln")]
mod cmd_ln;
#[cfg(feature = "logname")]
mod cmd_logname;
#[cfg(feature = "ls")]
mod cmd_ls;
#[cfg(feature = "md5sum")]
mod cmd_md5sum;
#[cfg(feature = "mkdir")]
mod cmd_mkdir;
#[cfg(feature = "mkfifo")]
mod cmd_mkfifo;
#[cfg(feature = "mknod")]
mod cmd_mknod;
#[cfg(feature = "mktemp")]
mod cmd_mktemp;
#[cfg(feature = "mv")]
mod cmd_mv;
#[cfg(feature = "nice")]
mod cmd_nice;
#[cfg(feature = "nl")]
mod cmd_nl;
#[cfg(feature = "nohup")]
mod cmd_nohup;
#[cfg(feature = "nproc")]
mod cmd_nproc;
#[cfg(feature = "od")]
mod cmd_od;
#[cfg(feature = "paste")]
mod cmd_paste;
#[cfg(feature = "pathchk")]
mod cmd_pathchk;
#[cfg(feature = "pinky")]
mod cmd_pinky;
#[cfg(feature = "pr")]
mod cmd_pr;
#[cfg(feature = "printenv")]
mod cmd_printenv;
#[cfg(feature = "printf")]
mod cmd_printf;
#[cfg(feature = "ptx")]
mod cmd_ptx;
#[cfg(feature = "pwd")]
mod cmd_pwd;
#[cfg(feature = "readlink")]
mod cmd_readlink;
#[cfg(feature = "realpath")]
mod cmd_realpath;
#[cfg(feature = "rm")]
mod cmd_rm;
#[cfg(feature = "rmdir")]
mod cmd_rmdir;
#[cfg(feature = "seq")]
mod cmd_seq;
#[cfg(feature = "sha1sum")]
mod cmd_sha1sum;
#[cfg(feature = "sha224sum")]
mod cmd_sha224sum;
#[cfg(feature = "sha256sum")]
mod cmd_sha256sum;
#[cfg(feature = "sha384sum")]
mod cmd_sha384sum;
#[cfg(feature = "sha512sum")]
mod cmd_sha512sum;
#[cfg(feature = "shred")]
mod cmd_shred;
#[cfg(feature = "shuf")]
mod cmd_shuf;
#[cfg(feature = "sleep")]
mod cmd_sleep;
#[cfg(feature = "sort")]
mod cmd_sort;
#[cfg(feature = "split")]
mod cmd_split;
#[cfg(feature = "stat")]
mod cmd_stat;
#[cfg(feature = "stdbuf")]
mod cmd_stdbuf;
#[cfg(feature = "stty")]
mod cmd_stty;
#[cfg(feature = "sum")]
mod cmd_sum;
#[cfg(feature = "sync")]
mod cmd_sync;
#[cfg(feature = "tac")]
mod cmd_tac;
#[cfg(feature = "tail")]
mod cmd_tail;
#[cfg(feature = "tee")]
mod cmd_tee;
#[cfg(feature = "test")]
mod cmd_test;
#[cfg(feature = "timeout")]
mod cmd_timeout;
#[cfg(feature = "touch")]
mod cmd_touch;
#[cfg(feature = "tr")]
mod cmd_tr;
#[cfg(feature = "true")]
mod cmd_true;
#[cfg(feature = "truncate")]
mod cmd_truncate;
#[cfg(feature = "tsort")]
mod cmd_tsort;
#[cfg(feature = "tty")]
mod cmd_tty;
#[cfg(feature = "uname")]
mod cmd_uname;
#[cfg(feature = "unexpand")]
mod cmd_unexpand;
#[cfg(feature = "uniq")]
mod cmd_uniq;
#[cfg(feature = "unlink")]
mod cmd_unlink;
#[cfg(feature = "users")]
mod cmd_users;
#[cfg(feature = "wc")]
mod cmd_wc;
#[cfg(feature = "who")]
mod cmd_who;
#[cfg(feature = "whoami")]
mod cmd_whoami;
#[cfg(feature = "yes")]
mod cmd_yes;

// Re-export command functions
#[cfg(feature = "base64")]
use cmd_base64::base64_main;
#[cfg(feature = "basename")]
use cmd_basename::basename_main;
#[cfg(feature = "cat")]
use cmd_cat::cat_main;
#[cfg(feature = "chmod")]
use cmd_chmod::chmod_main;
#[cfg(feature = "chown")]
use cmd_chown::chown_main;
#[cfg(feature = "cksum")]
use cmd_cksum::cksum_main;
#[cfg(feature = "comm")]
use cmd_comm::comm_main;
#[cfg(feature = "cp")]
use cmd_cp::cp_main;
#[cfg(feature = "cut")]
use cmd_cut::cut_main;
#[cfg(feature = "date")]
use cmd_date::date_main;
#[cfg(feature = "dd")]
use cmd_dd::dd_main;
#[cfg(feature = "df")]
use cmd_df::df_main;
#[cfg(feature = "dir")]
use cmd_dir::dir_main;
#[cfg(feature = "dirname")]
use cmd_dirname::dirname_main;
#[cfg(feature = "du")]
use cmd_du::du_main;
#[cfg(feature = "echo")]
use cmd_echo::echo_main;
#[cfg(feature = "env")]
use cmd_env::env_main;
#[cfg(feature = "expand")]
use cmd_expand::expand_main;
#[cfg(feature = "expr")]
use cmd_expr::expr_main;
#[cfg(feature = "factor")]
use cmd_factor::factor_main;
#[cfg(feature = "false")]
use cmd_false::false_main;
#[cfg(feature = "fmt")]
use cmd_fmt::fmt_main;
#[cfg(feature = "fold")]
use cmd_fold::fold_main;
#[cfg(feature = "head")]
use cmd_head::head_main;
#[cfg(feature = "hostid")]
use cmd_hostid::hostid_main;
#[cfg(feature = "id")]
use cmd_id::id_main;
#[cfg(feature = "join")]
use cmd_join::join_main;
#[cfg(feature = "link")]
use cmd_link::link_main;
#[cfg(feature = "ln")]
use cmd_ln::ln_main;
#[cfg(feature = "logname")]
use cmd_logname::logname_main;
#[cfg(feature = "ls")]
use cmd_ls::ls_main;
#[cfg(feature = "md5sum")]
use cmd_md5sum::md5sum_main;
#[cfg(feature = "mkdir")]
use cmd_mkdir::mkdir_main;
#[cfg(feature = "mkfifo")]
use cmd_mkfifo::mkfifo_main;
#[cfg(feature = "mknod")]
use cmd_mknod::mknod_main;
#[cfg(feature = "mktemp")]
use cmd_mktemp::mktemp_main;
#[cfg(feature = "mv")]
use cmd_mv::mv_main;
#[cfg(feature = "nice")]
use cmd_nice::nice_main;
#[cfg(feature = "nl")]
use cmd_nl::nl_main;
#[cfg(feature = "nohup")]
use cmd_nohup::nohup_main;
#[cfg(feature = "nproc")]
use cmd_nproc::nproc_main;
#[cfg(feature = "od")]
use cmd_od::od_main;
#[cfg(feature = "paste")]
use cmd_paste::paste_main;
#[cfg(feature = "pathchk")]
use cmd_pathchk::pathchk_main;
#[cfg(feature = "pinky")]
use cmd_pinky::pinky_main;
#[cfg(feature = "pr")]
use cmd_pr::pr_main;
#[cfg(feature = "printenv")]
use cmd_printenv::printenv_main;
#[cfg(feature = "printf")]
use cmd_printf::printf_main;
#[cfg(feature = "ptx")]
use cmd_ptx::ptx_main;
#[cfg(feature = "pwd")]
use cmd_pwd::pwd_main;
#[cfg(feature = "readlink")]
use cmd_readlink::readlink_main;
#[cfg(feature = "realpath")]
use cmd_realpath::realpath_main;
#[cfg(feature = "rm")]
use cmd_rm::rm_main;
#[cfg(feature = "rmdir")]
use cmd_rmdir::rmdir_main;
#[cfg(feature = "seq")]
use cmd_seq::seq_main;
#[cfg(feature = "sha1sum")]
use cmd_sha1sum::sha1sum_main;
#[cfg(feature = "sha224sum")]
use cmd_sha224sum::sha224sum_main;
#[cfg(feature = "sha256sum")]
use cmd_sha256sum::sha256sum_main;
#[cfg(feature = "sha384sum")]
use cmd_sha384sum::sha384sum_main;
#[cfg(feature = "sha512sum")]
use cmd_sha512sum::sha512sum_main;
#[cfg(feature = "shred")]
use cmd_shred::shred_main;
#[cfg(feature = "shuf")]
use cmd_shuf::shuf_main;
#[cfg(feature = "sleep")]
use cmd_sleep::sleep_main;
#[cfg(feature = "sort")]
use cmd_sort::sort_main;
#[cfg(feature = "split")]
use cmd_split::split_main;
#[cfg(feature = "stat")]
use cmd_stat::stat_main;
#[cfg(feature = "stdbuf")]
use cmd_stdbuf::stdbuf_main;
#[cfg(feature = "stty")]
use cmd_stty::stty_main;
#[cfg(feature = "sum")]
use cmd_sum::sum_main;
#[cfg(feature = "sync")]
use cmd_sync::sync_main;
#[cfg(feature = "tac")]
use cmd_tac::tac_main;
#[cfg(feature = "tail")]
use cmd_tail::tail_main;
#[cfg(feature = "tee")]
use cmd_tee::tee_main;
#[cfg(feature = "test")]
use cmd_test::test_main;
#[cfg(feature = "timeout")]
use cmd_timeout::timeout_main;
#[cfg(feature = "touch")]
use cmd_touch::touch_main;
#[cfg(feature = "tr")]
use cmd_tr::tr_main;
#[cfg(feature = "true")]
use cmd_true::true_main;
#[cfg(feature = "truncate")]
use cmd_truncate::truncate_main;
#[cfg(feature = "tsort")]
use cmd_tsort::tsort_main;
#[cfg(feature = "tty")]
use cmd_tty::tty_main;
#[cfg(feature = "uname")]
use cmd_uname::uname_main;
#[cfg(feature = "unexpand")]
use cmd_unexpand::unexpand_main;
#[cfg(feature = "uniq")]
use cmd_uniq::uniq_main;
#[cfg(feature = "unlink")]
use cmd_unlink::unlink_main;
#[cfg(feature = "users")]
use cmd_users::users_main;
#[cfg(feature = "wc")]
use cmd_wc::wc_main;
#[cfg(feature = "who")]
use cmd_who::who_main;
#[cfg(feature = "whoami")]
use cmd_whoami::whoami_main;
#[cfg(feature = "yes")]
use cmd_yes::yes_main;

fn main() {
    let args: Vec<String> = env::args().collect();
    let program_name = args.get(0).map(|s| s.as_str()).unwrap_or("coreutils");

    // Extract command name from program name (e.g., /usr/bin/ls -> ls)
    let cmd = program_name.split('/').next_back().unwrap_or(program_name);

    let exit_code = match cmd {
        #[cfg(feature = "base64")]
        "base64" => base64_main(&args),
        #[cfg(feature = "basename")]
        "basename" => basename_main(&args),
        #[cfg(feature = "cat")]
        "cat" => cat_main(&args),
        #[cfg(feature = "chmod")]
        "chmod" => chmod_main(&args),
        #[cfg(feature = "chown")]
        "chown" => chown_main(&args),
        #[cfg(feature = "cksum")]
        "cksum" => cksum_main(&args),
        #[cfg(feature = "comm")]
        "comm" => comm_main(&args),
        #[cfg(feature = "cp")]
        "cp" => cp_main(&args),
        #[cfg(feature = "cut")]
        "cut" => cut_main(&args),
        #[cfg(feature = "date")]
        "date" => date_main(&args),
        #[cfg(feature = "dd")]
        "dd" => dd_main(&args),
        #[cfg(feature = "df")]
        "df" => df_main(&args),
        #[cfg(feature = "dir")]
        "dir" => dir_main(&args),
        #[cfg(feature = "dirname")]
        "dirname" => dirname_main(&args),
        #[cfg(feature = "du")]
        "du" => du_main(&args),
        #[cfg(feature = "echo")]
        "echo" => echo_main(&args),
        #[cfg(feature = "env")]
        "env" => env_main(&args),
        #[cfg(feature = "expand")]
        "expand" => expand_main(&args),
        #[cfg(feature = "expr")]
        "expr" => expr_main(&args),
        #[cfg(feature = "factor")]
        "factor" => factor_main(&args),
        #[cfg(feature = "false")]
        "false" => false_main(&args),
        #[cfg(feature = "fmt")]
        "fmt" => fmt_main(&args),
        #[cfg(feature = "fold")]
        "fold" => fold_main(&args),
        #[cfg(feature = "head")]
        "head" => head_main(&args),
        #[cfg(feature = "hostid")]
        "hostid" => hostid_main(&args),
        #[cfg(feature = "id")]
        "id" => id_main(&args),
        #[cfg(feature = "join")]
        "join" => join_main(&args),
        #[cfg(feature = "link")]
        "link" => link_main(&args),
        #[cfg(feature = "ln")]
        "ln" => ln_main(&args),
        #[cfg(feature = "logname")]
        "logname" => logname_main(&args),
        #[cfg(feature = "ls")]
        "ls" => ls_main(&args),
        #[cfg(feature = "md5sum")]
        "md5sum" => md5sum_main(&args),
        #[cfg(feature = "mkdir")]
        "mkdir" => mkdir_main(&args),
        #[cfg(feature = "mkfifo")]
        "mkfifo" => mkfifo_main(&args),
        #[cfg(feature = "mknod")]
        "mknod" => mknod_main(&args),
        #[cfg(feature = "mktemp")]
        "mktemp" => mktemp_main(&args),
        #[cfg(feature = "mv")]
        "mv" => mv_main(&args),
        #[cfg(feature = "nice")]
        "nice" => nice_main(&args),
        #[cfg(feature = "nl")]
        "nl" => nl_main(&args),
        #[cfg(feature = "nohup")]
        "nohup" => nohup_main(&args),
        #[cfg(feature = "nproc")]
        "nproc" => nproc_main(&args),
        #[cfg(feature = "od")]
        "od" => od_main(&args),
        #[cfg(feature = "paste")]
        "paste" => paste_main(&args),
        #[cfg(feature = "pathchk")]
        "pathchk" => pathchk_main(&args),
        #[cfg(feature = "pinky")]
        "pinky" => pinky_main(&args),
        #[cfg(feature = "pr")]
        "pr" => pr_main(&args),
        #[cfg(feature = "printenv")]
        "printenv" => printenv_main(&args),
        #[cfg(feature = "printf")]
        "printf" => printf_main(&args),
        #[cfg(feature = "ptx")]
        "ptx" => ptx_main(&args),
        #[cfg(feature = "pwd")]
        "pwd" => pwd_main(&args),
        #[cfg(feature = "readlink")]
        "readlink" => readlink_main(&args),
        #[cfg(feature = "realpath")]
        "realpath" => realpath_main(&args),
        #[cfg(feature = "rm")]
        "rm" => rm_main(&args),
        #[cfg(feature = "rmdir")]
        "rmdir" => rmdir_main(&args),
        #[cfg(feature = "seq")]
        "seq" => seq_main(&args),
        #[cfg(feature = "sha1sum")]
        "sha1sum" => sha1sum_main(&args),
        #[cfg(feature = "sha224sum")]
        "sha224sum" => sha224sum_main(&args),
        #[cfg(feature = "sha256sum")]
        "sha256sum" => sha256sum_main(&args),
        #[cfg(feature = "sha384sum")]
        "sha384sum" => sha384sum_main(&args),
        #[cfg(feature = "sha512sum")]
        "sha512sum" => sha512sum_main(&args),
        #[cfg(feature = "shred")]
        "shred" => shred_main(&args),
        #[cfg(feature = "shuf")]
        "shuf" => shuf_main(&args),
        #[cfg(feature = "sleep")]
        "sleep" => sleep_main(&args),
        #[cfg(feature = "sort")]
        "sort" => sort_main(&args),
        #[cfg(feature = "split")]
        "split" => split_main(&args),
        #[cfg(feature = "stat")]
        "stat" => stat_main(&args),
        #[cfg(feature = "stdbuf")]
        "stdbuf" => stdbuf_main(&args),
        #[cfg(feature = "stty")]
        "stty" => stty_main(&args),
        #[cfg(feature = "sum")]
        "sum" => sum_main(&args),
        #[cfg(feature = "sync")]
        "sync" => sync_main(&args),
        #[cfg(feature = "tac")]
        "tac" => tac_main(&args),
        #[cfg(feature = "tail")]
        "tail" => tail_main(&args),
        #[cfg(feature = "tee")]
        "tee" => tee_main(&args),
        #[cfg(feature = "test")]
        "test" | "[" => test_main(&args),
        #[cfg(feature = "timeout")]
        "timeout" => timeout_main(&args),
        #[cfg(feature = "touch")]
        "touch" => touch_main(&args),
        #[cfg(feature = "tr")]
        "tr" => tr_main(&args),
        #[cfg(feature = "true")]
        "true" => true_main(&args),
        #[cfg(feature = "truncate")]
        "truncate" => truncate_main(&args),
        #[cfg(feature = "tsort")]
        "tsort" => tsort_main(&args),
        #[cfg(feature = "tty")]
        "tty" => tty_main(&args),
        #[cfg(feature = "uname")]
        "uname" => uname_main(&args),
        #[cfg(feature = "unexpand")]
        "unexpand" => unexpand_main(&args),
        #[cfg(feature = "uniq")]
        "uniq" => uniq_main(&args),
        #[cfg(feature = "unlink")]
        "unlink" => unlink_main(&args),
        #[cfg(feature = "users")]
        "users" => users_main(&args),
        #[cfg(feature = "wc")]
        "wc" => wc_main(&args),
        #[cfg(feature = "who")]
        "who" => who_main(&args),
        #[cfg(feature = "whoami")]
        "whoami" => whoami_main(&args),
        #[cfg(feature = "yes")]
        "yes" => yes_main(&args),
        _ => {
            eprintln!("{}: unrecognized command '{}'", program_name, cmd);
            eprintln!("Try '{} --help' for more information.", program_name);
            1
        }
    };

    process::exit(exit_code);
}

/// Helper to create command entry points
macro_rules! cmd_main {
    ($name:ident, $mod:ident) => {
        #[cfg(feature = $name)]
        pub fn $mod_main(args: &[String]) -> i32 {
            $mod::$name(args)
        }
    };
}