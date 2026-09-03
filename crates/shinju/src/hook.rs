//! `eval "$(sj hook)"` — bash/zsh wrappers so `sj` / `sj switch` cds.

/// bash/zsh snippet defining `sj` and `shinju`.
pub fn script() -> &'static str {
    r#"sj() {
  if [ "$1" = switch ]; then
    case " $* " in
      *" --json "*) command sj "$@" ;;
      *)
        local dir
        dir=$(SHINJU_HOOK=1 command sj "$@") || return
        [ -n "$dir" ] && cd -- "$dir"
        ;;
    esac
  elif [ $# -eq 0 ] && [ -t 1 ]; then
    local dir
    dir=$(SHINJU_HOOK=1 command sj) || return
    [ -n "$dir" ] && cd -- "$dir"
  else
    command sj "$@"
  fi
}
shinju() {
  if [ "$1" = switch ]; then
    case " $* " in
      *" --json "*) command shinju "$@" ;;
      *)
        local dir
        dir=$(SHINJU_HOOK=1 command shinju "$@") || return
        [ -n "$dir" ] && cd -- "$dir"
        ;;
    esac
  elif [ $# -eq 0 ] && [ -t 1 ]; then
    local dir
    dir=$(SHINJU_HOOK=1 command shinju) || return
    [ -n "$dir" ] && cd -- "$dir"
  else
    command shinju "$@"
  fi
}
"#
}

pub fn capture_active() -> bool {
    std::env::var_os("SHINJU_HOOK").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_should_wrap_sj_and_shinju_switch() {
        let s = script();
        assert!(s.contains("sj()"));
        assert!(s.contains("shinju()"));
        assert!(s.contains("command sj"));
        assert!(s.contains("command shinju"));
        assert!(s.contains("cd --"));
        assert!(s.contains("--json"));
    }

    #[test]
    fn script_should_wrap_no_args_when_stdout_is_tty() {
        let s = script();
        assert!(s.contains("[ $# -eq 0 ] && [ -t 1 ]"));
    }

    #[test]
    fn script_should_set_shinju_hook_when_capturing() {
        let s = script();
        assert!(s.contains("SHINJU_HOOK=1 command sj"));
        assert!(s.contains("SHINJU_HOOK=1 command shinju"));
    }
}
