#!/bin/sh
# Slims this macOS down (docs/macos-apps.md#a-slim-macos). `install` runs it
# first, while the password that `sudo` just asked for still counts.
#
# macOS starts only from a system volume that is as Apple signed it, so no
# part of macOS can be removed. What works in the background for nobody is
# switched off instead, by macOS's own `launchctl disable`, which System
# Integrity Protection allows. Updates, XProtect and the App Store stay.
# `launchctl enable` turns one on again. Run again, it changes nothing more.
set -u

size() {
	echo "$1: $(ps ax | wc -l | tr -d ' ') processes, $(memory_pressure -Q | tail -n 1)"
}

# off DOMAIN NAME...: for good, and at once where macOS lets it.
off() {
	domain=$1
	shift
	case $domain in system) as=sudo ;; *) as= ;; esac
	for name; do
		$as launchctl disable "$domain/com.apple.$name" || echo "$name stays on"
		$as launchctl bootout "$domain/com.apple.$name" 2>/dev/null || true
	done
}

size "Before"

# The index of the disk, for a search that this desktop has itself, and
# backups to a disk that nobody can plug in.
sudo mdutil -a -i off >/dev/null || echo "Spotlight stays on"
sudo tmutil disable || echo "Time Machine stays on"
# LosOS puts this Mac to sleep from outside, so a file for that is no use.
sudo pmset -a hibernatemode 0 || true
sudo rm -f /private/var/vm/sleepimage

# Reports to Apple.
off system analyticsd SubmitDiagInfo ecosystemanalyticsd osanalytics.osanalyticshelper \
	wifianalyticsd audioanalyticsd triald.system
defaults write com.apple.assistant.support "Siri Data Sharing Opt-In Status" -int 2

# Siri, suggestions and Apple Intelligence; faces and objects in photos; and
# tips, widgets, advertising, Screen Time and Find My. What an app needs once
# it is open (Game Center, FaceTime, Home, Weather) stays.
off "gui/$(id -u)" \
	Siri.agent assistantd assistant_service siriinferenced siriknowledged sirittsd \
	suggestd proactived proactiveeventtrackerd parsecd parsec-fbf knowledgeconstructiond \
	intelligenceplatformd intelligencecontextd intelligenceflowd generativeexperiencesd triald \
	photoanalysisd mediaanalysisd mediastream.mstreamd \
	tipsd chronod ap.adprivacyd ap.promotedcontentd UsageTrackingAgent ScreenTimeAgent \
	findmy.findmylocateagent icloud.findmydeviced.findmydevice-user-agent
defaults write com.apple.assistant.support "Assistant Enabled" -bool false
defaults write com.apple.Siri StatusMenuVisible -bool false

# Windows here open and close at this desktop's own pace.
defaults write -g NSAutomaticWindowAnimationsEnabled -bool false

size "After"
