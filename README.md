# fortinet-wifi-autologin

logs you back into wifi that uses a fortinet login page, so you don't have to keep doing it
yourself.

it checks if the internet actually works, and if the login page is in the way it fills it in for
you.

## what's in here

- `src/`: windows tray app in rust. checks every 5 seconds, green icon means connected, red means
  it isn't. adds itself to startup on first run
- `script.py`: the original python version, same thing in a terminal
- `scriptable/wifi.js`: iphone version for [scriptable](https://scriptable.app), run it from a
  widget or a shortcut
- `cycle.md`: every request it makes, step by step

## windows app

needs rust. save your login in windows credential manager (it asks for the password):

```
cmdkey /generic:wifi-monitor/fortinet /user:YOUR_USERNAME /pass
```

then build it and run the exe:

```
cargo build --release
target\release\wifi.exe
```

put the exe where you want it before the first run, since the startup shortcut points there.

## python

```
pip install requests beautifulsoup4
```

set `WIFI_USERNAME` and `WIFI_PASSWORD` as environment variables, then `python script.py`.

## iphone

paste `scriptable/wifi.js` into scriptable and fill in the username, password and portal url at
the top. don't commit your filled in copy.

## heads up

it doesn't check which network you're on, and the windows and python versions ignore certificate
errors on the login page. so on someone else's wifi with a similar login page, it could send your
login there. quit it when you're not on your own network.
