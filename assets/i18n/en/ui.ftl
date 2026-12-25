# HUD and menu text. Every key must also exist in id/ui.ftl.
loading = Preparing the world…
stat-fps = Frame rate
stat-fps-value = { $value } fps
stat-tick = Tick time
stat-tick-value = { $value } ms
stat-units = Units
stat-gpu = GPU
language-switch = Bahasa Indonesia
language-switch-label = Switch language to Indonesian
world-label = Game map
gpu-restoring = Restoring the view…
error-title = The game cannot be shown
error-gpu = This browser offers neither WebGPU nor WebGL2. Update the browser, or turn on graphics acceleration in its settings, then reload the page.
error-start = Part of the game failed to load. Check your connection, then reload the page.

# Start menu
menu-tagline = From the Stone Age to the AI Age. Build your city, then take theirs.
menu-rivals = Rivals
menu-rivals-value = { $count ->
    [one] { $count } bot, Easy level
   *[other] { $count } bots, Easy level
}
menu-from = Start in
menu-to = Play until
menu-kind = Map type
kind-continent = Continent
kind-continent-about = One landmass with lakes and mountains
kind-islands = Islands
kind-islands-about = Rivals can only be reached by ship
kind-great-river = Great River
kind-great-river-about = A deep river splits the map, with a few crossings
kind-delta = Delta and Mangroves
kind-delta-about = Many shallow channels and swamps
kind-desert = Desert and Oases
kind-desert-about = Farms only thrive at oases. Troops without supply slowly weaken
kind-steppe = Steppe
kind-steppe-about = Open plains, plenty of game and few forests
kind-mountains = Mountains
kind-mountains-about = Ore-rich mountains divide the players, with passes between them
kind-snow = Snowy North
kind-snow-about = Start in a green valley. Troops without supply weaken in the snow
menu-map = Map size
map-small = Small
map-medium = Medium
map-large = Large
map-size = { $size } × { $size } tiles
map-room = Fits { $count } players
menu-start = Start playing

# Pause and end
pause-title = Paused
pause-hint = Orders you give now are carried out when the game resumes.
pause-resume = Resume
pause-resign = Resign
pause-leave = Leave to menu
pause-text-size = Text size
end-won = Victory
end-won-about = Every rival city has fallen to you.
end-lost = Defeat
end-lost-about = Your last city has fallen.
end-resigned-about = You resigned.
end-won-score = Time is up and your score is the highest.
end-lost-score = Time is up and a rival has a higher score.
end-score = Player { $player } score
end-duration = Match length
end-age = Final age
end-again = Play again
end-watch = View the map

# Top bar
bar-income-about = Income { $value } per minute. Trade cap { $cap } per minute.
bar-capped = This income has reached the trade cap of { $cap } per minute, so part of it is wasted. Move workers or advance to the next age.
bar-population = Troops
bar-population-about = { $count } of { $cap } troop places in use. Build Houses for more room. Workers do not count.
bar-workers = Workers
bar-workers-about = You have { $count } workers.
bar-score = Player { $player }, score { $score }
bar-idle = Idle: { $count }
bar-idle-about = Select idle workers one by one.
bar-army = Whole army
bar-army-about = Select all your troops.
bar-advancing = On the way to the next age: { $percent }%
bar-pause = Pause
bar-menu = Menu
bar-queue = Queue
bar-queue-about = The next order is added to the queue instead of replacing the current one.

# Selection
pick-none = Nothing selected
pick-none-mouse = Click a unit or building. Drag to select several units at once.
pick-none-touch = Tap a unit or building. Hold and drag to select several units.
pick-hp = Health
pick-attack = Attack
pick-armor = Armor
pick-range = Range
pick-staff = { $count } of { $cap } workers
pick-load = Inside: { $count } of { $cap }
pick-output = { $value } { $item } per minute
pick-building = Under construction: { $percent }%
pick-enemy = Belongs to player { $player }
pick-several = { $count } units
pick-rank = Veteran { $rank }
pick-weary = Out of supply: { $count } of { $total } units are weakening. Bring a supply wagon or go home.
pick-waiting = Waiting for room
pick-cancel = Cancel { $item }
minimap-label = Minimap. Click to move the view.
group-label = Group { $number }

# Command buttons
menu-economy = Economy buildings
menu-military = Military buildings
menu-industry = Industry buildings
menu-back = Back
menu-more = More
menu-focus = City focus
    .about = One choice for this city. The bonus is 15% and applies only inside this city's borders.
menu-policy = National policy
    .about = One choice for your whole nation. You can change it every 2 minutes.
focus-farming = Farming city
    .about = Food inside this city's borders +15%.
focus-industry = Industrial city
    .about = Wood, Mineral, and Energy inside this city's borders +15%.
focus-trade = Trading city
    .about = Wealth inside this city's borders +15%.
focus-science = Science city
    .about = Knowledge inside this city's borders +15%.
focus-military = Military city
    .about = Units trained inside this city's borders finish 15% faster.
policy-agrarian = Agrarian
    .about = All Food +10%.
policy-trade = Trade
    .about = Commerce cap +10%.
policy-science = Science
    .about = All research and age costs −10%.
policy-military = Military
    .about = All combat unit costs −8%.
policy-industry = Industry
    .about = Building and vehicle costs −10%.
action-build = Build { $item }
action-train = Train { $item }
action-upgrade = Upgrade to { $item }
action-research = Research { $item }
action-advance = Advance to { $item }
action-attack-move = Attack-move
action-stop = Stop
action-demolish = Cancel construction
action-rally = Rally point
action-unload = Send troops out
action-drop = Drop paratroopers
    .about = Up to 40 tiles from the base, on land you can see right now.
stance-aggressive = Aggressive stance
stance-defensive = Defensive stance
stance-hold-fire = Hold fire
formation-line = Line formation
formation-box = Box formation
formation-spread = Spread formation
trade-title = Trade { $sold } { $sell } for { $bought } { $buy }
time-seconds = { $value } seconds
reason-cost = You do not have enough resources yet.
reason-population = Your troop places are full. This unit waits until there is a new House.
reason-city-limit = You already have as many cities as this age allows. Advance to unlock the next one.
reason-focus-pending = The bonus starts one minute after you change it.
reason-focus-wait = Changing the focus takes 60 seconds. The city has no bonus until then.
reason-policy-wait = You can change the policy again after this time.

# Mode hints
mode-build = Choose a place for { $item }. Right-click or press Esc to cancel.
mode-build-touch = Tap a place for { $item }.
mode-blocked = You cannot build here. Find open ground inside your borders; lodges, camps, and mines must be near their deposit. A new city can stand outside your borders, but not close to another city.
mode-attack = Choose where to attack.
mode-drop = Choose where to land. Up to 40 tiles from the base, and it must be in sight.
mode-rally = Choose a rally point for new units.

# News
alert-researched = Research complete: { $item }
alert-upgraded = Troops upgraded to { $item }
alert-advanced = You have entered the { $item }
alert-rival-advanced = Player { $player } has entered the { $item }
alert-defeated = Player { $player } has been defeated
alert-building-lost = Building destroyed: { $item }
alert-attacked = You are losing troops. Click to look.
alert-last-call = Time is almost up. The highest score will win.
alert-satellite = Your satellite is passing over. The whole map is visible for a moment.
alert-no-drop = You cannot drop there. Choose land in sight, up to 40 tiles from the base.

# First steps
guide-title = First steps
guide-gather = Select workers, then right-click the building where they should work.
guide-gather-touch = Tap workers, then tap the building where they should work.
guide-build = Build a Hunters' Lodge near game and a Lumber Camp near a forest.
guide-train = Select the Town Center to train workers and advance to the next age.
guide-fight = Build a Barracks, train infantry, then capture the rival Town Center.
guide-sail = Your rival is on another island. Build a Dock on the shore and train a Transport Ship. Right-click the ship to board, then right-click the island to land on.
guide-sail-touch = Your rival is on another island. Build a Dock on the shore and train a Transport Ship. Tap the ship to board, then tap the island to land on.
guide-close = Got it
