//! Agrupa un programa y sus procesos hijos para cerrarlos juntos, también si se cierra la aplicación.
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX};
use windows_sys::Win32::System::JobObjects::*;

/// Los programas auxiliares heredan este modo: si fallan no abren una ventana de Windows,
/// que además dejaría la aplicación esperando a que alguien la cierre.
pub fn sin_avisos_de_windows() {
    // SAFETY: solo cambia el modo de errores de este proceso.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
}

pub struct Trabajo(HANDLE);

impl Trabajo {
    pub fn con(hijo: &Child) -> Self {
        // SAFETY: `info` vive durante la llamada, su tamaño es el correcto y el identificador del hijo es válido.
        // Si algo falla, los identificadores nulos hacen que las llamadas siguientes no tengan efecto.
        unsafe {
            let t = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(t, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of_val(&info) as u32);
            AssignProcessToJobObject(t, hijo.as_raw_handle());
            Self(t)
        }
    }

    pub fn terminar(&self) {
        // SAFETY: el identificador sigue abierto hasta `drop`.
        unsafe { TerminateJobObject(self.0, 1) };
    }
}

impl Drop for Trabajo {
    fn drop(&mut self) {
        // SAFETY: se cierra una sola vez.
        unsafe { CloseHandle(self.0) };
    }
}
