-- Keys for the page `hopp`, sent to the frontmost application as a person
-- at the keyboard sends them (tools/macos_smoke.sh runs this after Vy.app's
-- window is shown): Space starts the game, W runs away from the eye, Space
-- is held for the full jump from the first island, and W is let go in the
-- air so the figure comes down on the first platform, where the coin is,
-- and stands there. Afterwards the game is still running. A held jump has
-- room to spare whatever the waits come to on a slow machine; a tapped one
-- only just clears the gap (granskning 0020:6).
tell application "System Events"
	key code 49
	delay 0.5
	key down "w"
	delay 0.6
	try
		key down " "
		delay 0.45
		key up "w"
		delay 0.3
		key up " "
	on error
		-- No held Space on this machine: the figure stops on the island.
		key up "w"
	end try
	delay 0.8
end tell
