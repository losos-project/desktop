# The choice screens

Under the EU's Digital Markets Act, an operating system with 45 million
monthly active end users in the EU is a gatekeeper (Art. 3(2)(b)), and a
gatekeeper must show users in the EEA a choice screen for the browser and the
search engine (Art. 6(3)). derisk has both screens and keeps them hidden.

## What turns them on

derisk reads `~/.local/state/derisk/policy.conf`:

```
choice_screens.browser = true
choice_screens.search = true
```

Nothing in LosOS writes `true` there. A daily count of users by country used to
decide it. The [pings](pings.md) that replaced that count carry no country and
only come from people who turned them on, so they can't tell how many users the
EU has.

## What they show

If a screen is on and nothing has been chosen yet, derisk opens Settings on its
Default apps page at login, and the page stays in Settings afterwards. Both
screens list their options in a new random order each time, with none
preselected. The browser screen offers the installed browsers and installs
others from Flathub.

![Settings' Default apps page opened at login: a Browser list and a Search engine list, each in random order with nothing chosen](images/choice-screens-default-apps.png)
