-- Keys for the page `hopp`, sent to the frontmost application as a person
-- at the keyboard sends them (tools/macos_smoke.sh runs this after Vy.app's
-- window is shown): Space starts the game, W runs away from the eye for a
-- second, Space jumps on the way. Afterwards the game is still running.
tell application "System Events"
	key code 49
	delay 0.5
	key down "w"
	delay 0.9
	key code 49
	delay 0.6
	key up "w"
end tell
