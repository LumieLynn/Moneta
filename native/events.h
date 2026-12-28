#pragma once

#include <stdint.h>
#include <stdbool.h>

// Read and write only on the main run loop.
void moneta_subscribe(bool wallpaper);
void moneta_wait(void);
void moneta_signal(void);
bool moneta_dark(void);
void moneta_observe_appearance(void);
void moneta_read_preferences(const char *path);
void moneta_desktop_changed(void);
uint64_t moneta_desktop_generation(void);
