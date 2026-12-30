## [0.2.0-beta.1] - 2026-12-30

### 💼 Other

- Update README.md
- Web App Launch Prefix (#11)

* initial sandboxing

* Update launcher.rs

* more

* working setup

* basic preset support

* relayout

* Update preferences_dialog.rs

* working preset

* stable preset, probably

* address preset saving

* fix appmanager preset app_id

* Update preferences_dialog.rs

* Update preferences_dialog.rs

* Update README.md

* rename to launcher prefix

* move the configuration to firefoxpwa

* apply button show on launch options when managed

* Launch options changes

- preset: none non-editable Launcher prefix
- Launcher prefix multiline UI

* launcher prefix monospace field

* refactor

* Update README.md

* mark Launch options as experimental

## [0.1.5] - 2026-12-21

### 💼 Other

- Create SECURITY.md
- Handle 403 on manifest detect
- Handle 429 on manifest detect
- Added cliff for changelogs
- Hide the searchbar by default (#14)

* hide the searchbar by default

* type-to-search while respecting existing shortcuts

* updated screenshots
- Update cliff.toml
- Updated cliff.toml exclusions

## [0.1.4] - 2026-12-19

### 🐛 Bug Fixes

- Regression by 1979abc38f57e7717025d8d812f7d296d7bf5555 (#12)

## [0.1.3] - 2026-12-18

### 🚜 Refactor

- Refactor

### 💼 Other

- Change launch animation to just wiggle

it's much simpler code wise than the overlay spinner. #10
- Update connector.rs
- Debounce spam shift+click launch
- Increase detect chance
- Update firefoxpwa-settings.png
- Ctrl+. to open firefoxpwa-related settings

## [0.1.2] - 2026-12-17

### 🚜 Refactor

- Fix indetion
- Cargo fmt --all

### 🧪 Testing

- Add unit tests for core logic and UI helpers

### 💼 Other

- Segregate flatpak readme
- Update README.md
- Update ci.yml
- List some categories by default based on firefoxpwa (#8)
- KNOWN_CATEGORIES
- Update README.md
- Added version check of the Native firefoxpwa (#7)

* added version check of the Native firefoxpwa

* convert to button and limit interval

* refactor: formatting

* Update firefoxpwa-settings.png
- Handle missing icons
- Change font-size min/max and preferences' minimum height
- Shift+Click on web app list (#10)

closes #9

## [0.1.1] - 2026-12-12

### 🐛 Bug Fixes

- Fix appimage-thumbnailer (#5)

### 💼 Other

- Split firefoxpwa_settings.rs for easy maintenance (#6)

## [0.1.0] - 2026-12-11

### 💼 Other

- Update README.md for AppManager sandbox issue
- Update README.md
- Update README.md
- Another sandboxing issue for README.md
- Update README.md

## [0.1.0-beta.5] - 2026-12-10

### 🚀 Features

- Added runtime installer
- Detect firefoxpwa-connector

### 🐛 Bug Fixes

- Launching webapps within ffpwa-manager getting tied to it

### 💼 Other

- Include FFPWA_SYSDATA and rename related settings
- Update .gitignore
- Update settings.rs
- Added Mozilla ToS and Privacy Notice on runtime install
- Update build-appimage.rs
- Update about.rs
- Add developer credit inside firefoxpwa settings too
- Handle env used by firefoxpwa, add mismatch warning
- Unofficial flatpak support (#3)

* Possible flatpak support

* fix(flatpak): webapps now installable

* fix(flatpak): launching and grouping

* initial RPM packaged download for binaries

* Add Links on FirefoxPWA RPM

* license stuff of PWAsForFirefox

* (flatpak): change directory of installed firefoxpwa

* fix building conflict

* remove -bare on flatpak
- Added `Managed` mode

firefoxpwa can be installed in-app not in system by downloading the
official RPM package of firefoxpwa.
- Handling --link properly
- Update firefoxpwa Maintenance icon and window width
- Remove flatpak gates and update screenshots

## [0.1.0-beta.4] - 2026-12-07

### 🐛 Bug Fixes

- Issue with zsync not updating

## [0.1.0-beta.3] - 2026-12-07

### 🐛 Bug Fixes

- Fix appearance preferences icon

### 🚜 Refactor

- More code cleanup

### 💼 Other

- Limit to 1 window
- Clear /dist first on build
- Limit the /dist deletion to the actual generated file
- Convert firefoxpwa settings to tab layout
- Properly label the ID in profile view
- Limit profile description to single line
- Build manifest if missing from available data
- Enforce url input
- Include `/` as a search shortcut

## [0.1.0-beta.2] - 2026-12-06

### 🐛 Bug Fixes

- Fix icon edit freezing

- omit dataURI
- clear button to reset to normal editing

### 🚜 Refactor

- ISSUE_TEMPLATE clean up, added more info around

### 💼 Other

- Change defaulticon of webapps
- Collapsible sidebar

- move profile title away from the header
- Updated screenshots for v0.1.0-beta.2
- Update README.md
- Resize icon preview to fix alignment

- fix alignment of cards
- Contain profile name and description and align with web apps
- Mobile-size compatibility
- Added search bar
- Put AppImage build in /dist
- Added suggestion to download icon url when its not supported by
launchers
- Split the app_dialog.rs into parts
- Split the menu before it grows
- Update screenshot
- Updated builder, added checksum on tools and the generated appimage
- Initial CI
- Update CI to support Node 24

## [0.1.0-beta.1] - 2026-12-04

### 💼 Other

- Limit icon url data URI
- Added zsync
- Prepare beta.1

## [0.1.0-alpha.6] - 2026-12-04

### 🐛 Bug Fixes

- Fix --update-tools to only update the tools

### 💼 Other

- Removed the launch icon

it doesn't fit well since this is supposed to be a manager, not a
launcher
- Added app font scale and targets wayland only
- Update screenshots
- Updated readme

- known issues
- updated screenshot
- Added more X-AppImage-*
- Re-layout install/edit webapp dialog and more

- added icon preview
- added icon picker in Icon URL Override
- move things around to fit
- remove auto select of profile when adding webapp, defaults to new
- Properly include -standard- name for the AppImage file

## [0.1.0-alpha.5] - 2026-12-03

### 💼 Other

- Fix long profile name and description

## [0.1.0-alpha.4] - 2026-12-03

### 💼 Other

- UI improvements

- Left align profile name and description
- smaller and muted profile description
- clearer profile name in the sidebar
- move Install button to the right

## [0.1.0-alpha.3] - 2026-12-03

### 🐛 Bug Fixes

- Fix style of count-badge

### 💼 Other

- Add main window screenshot
- Add screenshot to metainfo.xml
- Update README.md
- Update README.md

fix whitespace between releases and license
- Create FUNDING.yml
- Add launch icon in All Apps

- quickly launch a web app straight from the All Apps list
- change icon of Launch web app

## [0.1.0-alpha.2] - 2026-12-03

### 💼 Other

- Update build-appimage

- include bare variant for latest Distros
- fix release date not updating
- Update README.md

## [0.1.0-alpha.1] - 2026-12-03

### 💼 Other

- Initial
- Initial layout, functional display
- Profile editing
- Webapp editor and firefoxpwa preferences
- Uniform button labels in profile editing
- Proper warning for the linked runtime
- AppImage builder
- Update build shell and add placeholder metainfo
- Add LICENSE
- Initial README.md
- Update README.md header
- Under development
- Switch to rust than sh
- Update .gitignore
- Update .desktop categories
- Added keywords
- Update README.md

point to repo of firefoxpwa instead
- Install a site action dependecies
- Functional install and delete for profile and web app

- Install and Delete action for web apps
- Install and Delete action for profiles
- Move the preferences button to the top-right of the window
- Launch a web app in edit mode
- Added default css
- Update issue templates
- Update issue templates
- Change version to alpha.1

