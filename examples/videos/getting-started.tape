# Getting started: install koi, run koi setup, check everything with koi doctor (in an empty HOME).
# home: fresh
# poster: -1
Source examples/videos/settings.tape
Set TypingSpeed 25ms
Hide
Type `cd && export PS1='\w $ ' && clear`
Enter
Sleep 500ms
Show
Sleep 800ms
Type "curl --proto '=https' --tlsv1.2 -LsSf https://github.com/getkoi/koi/releases/download/v{{VERSION}}/koi-installer.sh | sh"
Sleep 400ms
Enter
Wait@120s /~ \$\s*$/
Sleep 3s
Type "clear"
Enter
Type "koi setup --yes"
Sleep 300ms
Enter
Wait@180s /~ \$\s*$/
Sleep 3s
Type "clear"
Enter
Type "koi doctor"
Sleep 300ms
Enter
Wait@60s /~ \$\s*$/
Sleep 5s
