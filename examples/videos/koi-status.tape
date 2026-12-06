# Bare koi in the demo repository: one skill copy is behind, koi names the fix, and after it
# everything is current.
# home: installed
# poster: 4
Source examples/videos/settings.tape
Set FontSize 20
Hide
# Make one installed copy of the helper skill older than koi, as after a partial update.
Type `cd "$KOI_VIDEO_REPO" && export PATH="$HOME/.cargo/bin:/usr/bin:/bin" PS1='\W $ ' && f="$(ls ~/.claude/skills/yokai/SKILL.md ~/.agents/skills/yokai/SKILL.md 2>/dev/null | head -1)" && sed -i.bak 's/version: "[^"]*"/version: "1.0.0-alpha.1"/' "$f" && rm "$f.bak" && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "koi"
Sleep 300ms
Enter
Sleep 7s
Type "koi setup --sync"
Sleep 300ms
Enter
Wait@120s /\$\s*$/
Sleep 3s
Type "clear"
Enter
Type "koi"
Sleep 300ms
Enter
Sleep 6s
