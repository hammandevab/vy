-- Keys for the page `hopp`, sent to the frontmost application as a person
-- at the keyboard sends them (tools/macos_smoke.sh runs this after Vy.app's
-- window is shown): Space starts the game, W runs away from the eye, Space
-- jumps from the first island, and W is let go in the air so the figure
-- comes down on the first platform, where the coin is, and stands there.
-- Afterwards the game is still running.
tell application "System Events"
	key code 49
	delay 0.5
	key down "w"
	delay 0.6
	key code 49
	delay 0.45
	key up "w"
	delay 1.0
end tell
