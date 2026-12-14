/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! `litevna64-flash`: flashes firmware onto a LiteVNA64. A GUI port of
//! `bootload_firmware.py` from `DiSlord/NanoVNA-V2-firmware`.

// Release builds on Windows open no console window next to the GUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//-~ Modules ~-
mod access;
mod device;
mod error;
mod firmware;
mod gui;
mod protocol;
mod worker;
//-~ Modules End ~-

//-~ Implementation of the entry point ~-

fn main() -> iced::Result {
    gui::run()
}
