//! Driver nativo de Framebuffer `/dev/fb0` e controlador E-Ink `imx_epdc_v2_fb` (`i.MX6SLL` / `rex`).
//!
//! Opera diretamente em luminância `Y8` (`1072x1448`, 1 byte/pixel = `1.552.256` bytes) e emite
//! `ioctl(MXCFB_SEND_UPDATE)` assíncrono em `WAVEFORM_MODE_DU` (menu instantâneo ~120 ms) e
//! `WAVEFORM_MODE_GC16` (texto/página em 16 tons Carta sem ghosting), com autodetecção da ABI
//! exata do kernel (`Lab126 Zelda/Rex` vs `NXP EPDC v2` vs `Lab126 Wario v1`).

use kindle_proto::dispositivos::{ALTURA_TELA_PW4, LARGURA_TELA_PW4};

pub const LARGURA_FB_PADRAO: usize = LARGURA_TELA_PW4 as usize;
pub const ALTURA_FB_PADRAO: usize = ALTURA_TELA_PW4 as usize;
pub const BYTES_BUFFER_Y8_PW4: usize = LARGURA_FB_PADRAO * ALTURA_FB_PADRAO; // 1.552.256 bytes (~1,52 MB)

// Constantes uapi/linux/mxcfb.h do driver imx_epdc_v2_fb (Linux 4.1.15-lab126)
pub const WAVEFORM_MODE_INIT: u32 = 0;
pub const WAVEFORM_MODE_DU: u32 = 1;
pub const WAVEFORM_MODE_GC16: u32 = 2;
pub const WAVEFORM_MODE_GC16_FAST: u32 = 3;
pub const WAVEFORM_MODE_A2: u32 = 6;
pub const WAVEFORM_MODE_AUTO: u32 = 257;

pub const UPDATE_MODE_PARTIAL: u32 = 0;
pub const UPDATE_MODE_FULL: u32 = 1;
pub const TEMP_USE_AMBIENT: i32 = 0x1000;
pub const EPDC_FLAG_ENABLE_INVERSION: u32 = 0x01;
pub const EPDC_FLAG_FORCE_MONOCHROME: u32 = 0x02;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoWaveformEpdc {
    /// Direct Update monocromático rápido (~120 ms) para abertura/fechamento de menu e botões.
    DuRapidoMenu,
    /// Grayscale Clearing 16 níveis parcial/rápido para virada de página normal sem piscar toda a tela.
    Gc16PaginaParcial,
    /// Grayscale Clearing 16 níveis completo (Full Refresh) periódico para eliminar ghosting acumulado.
    Gc16PaginaCompleta,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MxcfbRect {
    pub top: u32,
    pub left: u32,
    pub width: u32,
    pub height: u32,
}

impl MxcfbRect {
    pub const fn tela_inteira(largura: u32, altura: u32) -> Self {
        Self {
            top: 0,
            left: 0,
            width: largura,
            height: altura,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MxcfbAltBufferDataV2 {
    pub phys_addr: u32,
    pub width: u32,
    pub height: u32,
    pub alt_update_region: MxcfbRect,
}

/// ABI Lab126 `zelda`/`rex` (Kindle Oasis 2/3 & Paperwhite 4 `Linux 4.1.15-lab126`, 80 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MxcfbUpdateDataRex80 {
    pub update_region: MxcfbRect,
    pub waveform_mode: u32,
    pub update_mode: u32,
    pub update_marker: u32,
    pub temp: i32,
    pub flags: u32,
    pub dither_mode: i32,
    pub quant_bit: i32,
    pub alt_buffer_data: MxcfbAltBufferDataV2,
    pub hist_bw_waveform_mode: u32,
    pub hist_gray_waveform_mode: u32,
}

/// ABI Lab126 estendida com campo `ts_pxp` (84 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MxcfbUpdateDataRex84 {
    pub base: MxcfbUpdateDataRex80,
    pub ts_pxp: u32,
}

/// ABI NXP `imx_epdc_v2_fb` padrão Linux 4.1 (`mxcfb_update_data` sem campos `hist_*`, 72 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MxcfbUpdateDataNxpV2 {
    pub update_region: MxcfbRect,
    pub waveform_mode: u32,
    pub update_mode: u32,
    pub update_marker: u32,
    pub temp: i32,
    pub flags: u32,
    pub dither_mode: i32,
    pub quant_bit: i32,
    pub alt_buffer_data: MxcfbAltBufferDataV2,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MxcfbUpdateMarkerData {
    pub update_marker: u32,
    pub collision_test: u32,
}

/// Codifica macro `_IOW('F', nr, T)` do Linux ARMv7/x86.
pub const fn linux_iow_f<T>(nr: u8) -> u32 {
    (1u32 << 30)
        | ((std::mem::size_of::<T>() as u32) << 16)
        | ((b'F' as u32) << 8)
        | (nr as u32)
}

/// Codifica macro `_IOWR('F', nr, T)` do Linux ARMv7/x86.
pub const fn linux_iowr_f<T>(nr: u8) -> u32 {
    (3u32 << 30)
        | ((std::mem::size_of::<T>() as u32) << 16)
        | ((b'F' as u32) << 8)
        | (nr as u32)
}

pub const IOCTL_MXCFB_SEND_UPDATE_REX80: u32 = linux_iow_f::<MxcfbUpdateDataRex80>(0x2E);
pub const IOCTL_MXCFB_SEND_UPDATE_REX84: u32 = linux_iow_f::<MxcfbUpdateDataRex84>(0x2E);
pub const IOCTL_MXCFB_SEND_UPDATE_NXPV2: u32 = linux_iow_f::<MxcfbUpdateDataNxpV2>(0x2E);
pub const IOCTL_MXCFB_WAIT_COMPLETE_MARKER: u32 = linux_iowr_f::<MxcfbUpdateMarkerData>(0x2F);
pub const IOCTL_MXCFB_WAIT_COMPLETE_U32: u32 = linux_iow_f::<u32>(0x2F);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbiEpdcDetectada {
    NaoTestada,
    Lab126Rex80,
    Lab126Rex84,
    NxpEpdcV2_72,
    SimulacaoMemoria,
}

#[derive(Debug, Clone, Default)]
pub struct EstatisticasEpdc {
    pub refreshes_du: u64,
    pub refreshes_gc16_parcial: u64,
    pub refreshes_gc16_completo: u64,
    pub ultimo_marcador: u32,
}

/// Abstração unificada do Framebuffer EPDC (`/dev/fb0` real no Kindle ou backbuffer `Y8` em simulação).
#[allow(dead_code)]
pub struct DispositivoEpdcFb {
    largura: usize,
    altura: usize,
    stride_bytes: usize,
    bpp: u32,
    inverter_y8: bool,
    proximo_marcador: u32,
    abi_detectada: AbiEpdcDetectada,
    pub estatisticas: EstatisticasEpdc,
    backend: BackendFb,
}

enum BackendFb {
    #[cfg(target_os = "linux")]
    MmapLinux {
        fd: libc::c_int,
        ptr: *mut u8,
        tam_mapeado: usize,
    },
    Simulado {
        vram_y8: Vec<u8>,
    },
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Clone, Copy)]
struct FbFixScreeninfo {
    id: [u8; 16],
    smem_start: libc::c_ulong,
    smem_len: u32,
    type_: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    line_length: u32,
    mmio_start: libc::c_ulong,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FbBitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Clone, Copy)]
struct FbVarScreeninfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    nonstd: u32,
    activate: u32,
    height: u32,
    width: u32,
    accel_flags: u32,
    pixclock: u32,
    left_margin: u32,
    right_margin: u32,
    upper_margin: u32,
    lower_margin: u32,
    hsync_len: u32,
    vsync_len: u32,
    sync: u32,
    vmode: u32,
    rotate: u32,
    colorspace: u32,
    reserved: [u32; 4],
}

impl DispositivoEpdcFb {
    /// Cria instância simulada em memória `1072x1448` `Y8` para testes unitários e modo `--simulacao`.
    pub fn novo_simulado() -> Self {
        Self {
            largura: LARGURA_FB_PADRAO,
            altura: ALTURA_FB_PADRAO,
            stride_bytes: LARGURA_FB_PADRAO,
            bpp: 8,
            inverter_y8: false,
            proximo_marcador: 1,
            abi_detectada: AbiEpdcDetectada::SimulacaoMemoria,
            estatisticas: EstatisticasEpdc::default(),
            backend: BackendFb::Simulado {
                vram_y8: vec![0xFF; BYTES_BUFFER_Y8_PW4],
            },
        }
    }

    /// Abre `/dev/fb0` no Kindle Paperwhite 4 (`imx_epdc_v2_fb`) com mapeamento `mmap` direto.
    pub fn abrir_hardware(caminho_fb: &str, tentar_forcar_y8: bool) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        {
            use std::ffi::CString;
            let c_path = CString::new(caminho_fb)
                .map_err(|_| "Caminho inválido para dispositivo framebuffer".to_string())?;
            unsafe {
                let fd = libc::open(c_path.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
                if fd < 0 {
                    return Err(format!(
                        "Não foi possível abrir '{}': {}",
                        caminho_fb,
                        std::io::Error::last_os_error()
                    ));
                }

                let mut vinfo: FbVarScreeninfo = std::mem::zeroed();
                if libc::ioctl(fd, 0x4600 as _, &mut vinfo) < 0 {
                    let err = std::io::Error::last_os_error();
                    let _ = libc::close(fd);
                    return Err(format!("FBIOGET_VSCREENINFO falhou em '{}': {err}", caminho_fb));
                }

                if tentar_forcar_y8 && vinfo.bits_per_pixel != 8 {
                    let mut novo_v = vinfo;
                    novo_v.bits_per_pixel = 8;
                    novo_v.grayscale = 1; // GRAYSCALE_8BIT
                    if libc::ioctl(fd, 0x4601 as _, &mut novo_v) == 0 {
                        vinfo = novo_v;
                    }
                }

                let mut finfo: FbFixScreeninfo = std::mem::zeroed();
                if libc::ioctl(fd, 0x4602 as _, &mut finfo) < 0 {
                    let err = std::io::Error::last_os_error();
                    let _ = libc::close(fd);
                    return Err(format!("FBIOGET_FSCREENINFO falhou em '{}': {err}", caminho_fb));
                }

                let largura = (vinfo.xres as usize).max(1);
                let altura = (vinfo.yres as usize).max(1);
                let stride_bytes = (finfo.line_length as usize).max(largura * ((vinfo.bits_per_pixel as usize) / 8).max(1));
                let tam_mapeado = (finfo.smem_len as usize).max(stride_bytes * altura);

                let map_ptr = libc::mmap(
                    std::ptr::null_mut(),
                    tam_mapeado,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    fd,
                    0,
                );
                if map_ptr == libc::MAP_FAILED {
                    let err = std::io::Error::last_os_error();
                    let _ = libc::close(fd);
                    return Err(format!("Falha no mmap de '{}': {err}", caminho_fb));
                }

                // No Lab126 grayscale == 2 corresponde a GRAYSCALE_8BIT_INVERTED (0x00=branco, 0xFF=preto)
                let inverter_y8 = vinfo.bits_per_pixel == 8 && vinfo.grayscale == 2;

                Ok(Self {
                    largura,
                    altura,
                    stride_bytes,
                    bpp: vinfo.bits_per_pixel,
                    inverter_y8,
                    proximo_marcador: 1,
                    abi_detectada: AbiEpdcDetectada::NaoTestada,
                    estatisticas: EstatisticasEpdc::default(),
                    backend: BackendFb::MmapLinux {
                        fd,
                        ptr: map_ptr as *mut u8,
                        tam_mapeado,
                    },
                })
            }
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = (caminho_fb, tentar_forcar_y8);
            Err("Hardware /dev/fb0 disponível apenas em target Linux ARMv7; utilize modo --simulacao no Windows.".to_string())
        }
    }

    #[inline]
    pub fn largura(&self) -> usize {
        self.largura
    }

    #[inline]
    pub fn altura(&self) -> usize {
        self.altura
    }

    #[inline]
    pub fn abi_detectada(&self) -> AbiEpdcDetectada {
        self.abi_detectada
    }

    /// Copia a sub-região alterada do buffer `Y8` (`1072x1448`) para o `mmap` de `/dev/fb0`
    /// e dispara imediatamente `ioctl(MXCFB_SEND_UPDATE)`.
    /// Por padrão é **não-bloqueante** (`aguardar_conclusao = false`), permitindo à CPU renderizar
    /// especulativamente a página $N+1$ enquanto o DMA do EPDC move as microcápsulas E-Ink.
    pub fn apresentar_regiao_y8(
        &mut self,
        buffer_y8: &[u8],
        regiao: MxcfbRect,
        modo: ModoWaveformEpdc,
        aguardar_conclusao: bool,
    ) -> Result<u32, String> {
        let x0 = (regiao.left as usize).min(self.largura);
        let y0 = (regiao.top as usize).min(self.altura);
        let w = (regiao.width as usize).min(self.largura.saturating_sub(x0));
        let h = (regiao.height as usize).min(self.altura.saturating_sub(y0));
        if w == 0 || h == 0 {
            return Ok(self.estatisticas.ultimo_marcador);
        }

        if buffer_y8.len() < self.largura * self.altura {
            return Err(format!(
                "Buffer Y8 menor que a geometria do framebuffer ({} < {})",
                buffer_y8.len(),
                self.largura * self.altura
            ));
        }

        self.copiar_linhas_para_vram(buffer_y8, x0, y0, w, h);

        let marcador = self.proximo_marcador;
        self.proximo_marcador = self.proximo_marcador.wrapping_add(1).max(1);

        match modo {
            ModoWaveformEpdc::DuRapidoMenu => self.estatisticas.refreshes_du += 1,
            ModoWaveformEpdc::Gc16PaginaParcial => self.estatisticas.refreshes_gc16_parcial += 1,
            ModoWaveformEpdc::Gc16PaginaCompleta => self.estatisticas.refreshes_gc16_completo += 1,
        }
        self.estatisticas.ultimo_marcador = marcador;

        let rect_efetivo = MxcfbRect {
            top: y0 as u32,
            left: x0 as u32,
            width: w as u32,
            height: h as u32,
        };
        self.enviar_ioctl_epdc(rect_efetivo, modo, marcador, aguardar_conclusao)?;

        Ok(marcador)
    }

    fn copiar_linhas_para_vram(&mut self, src_y8: &[u8], x0: usize, y0: usize, w: usize, h: usize) {
        match &mut self.backend {
            BackendFb::Simulado { vram_y8 } => {
                for y in y0..(y0 + h) {
                    let ini = y * self.largura + x0;
                    vram_y8[ini..ini + w].copy_from_slice(&src_y8[ini..ini + w]);
                }
            }
            #[cfg(target_os = "linux")]
            BackendFb::MmapLinux {
                ptr, tam_mapeado, ..
            } => unsafe {
                let vram = std::slice::from_raw_parts_mut(*ptr, *tam_mapeado);
                match self.bpp {
                    8 => {
                        for y in y0..(y0 + h) {
                            let src_ini = y * self.largura + x0;
                            let dst_ini = y * self.stride_bytes + x0;
                            if dst_ini + w <= vram.len() {
                                if self.inverter_y8 {
                                    for dx in 0..w {
                                        vram[dst_ini + dx] = !src_y8[src_ini + dx];
                                    }
                                } else {
                                    vram[dst_ini..dst_ini + w]
                                        .copy_from_slice(&src_y8[src_ini..src_ini + w]);
                                }
                            }
                        }
                    }
                    16 => {
                        // Conversão rápida Y8 -> RGB565 caso o framebuffer esteja em 16 bpp
                        for y in y0..(y0 + h) {
                            let src_ini = y * self.largura + x0;
                            let dst_ini = y * self.stride_bytes + x0 * 2;
                            for dx in 0..w {
                                let l = src_y8[src_ini + dx] as u16;
                                let rgb565 = ((l >> 3) << 11) | ((l >> 2) << 5) | (l >> 3);
                                let bytes = rgb565.to_le_bytes();
                                if dst_ini + dx * 2 + 1 < vram.len() {
                                    vram[dst_ini + dx * 2] = bytes[0];
                                    vram[dst_ini + dx * 2 + 1] = bytes[1];
                                }
                            }
                        }
                    }
                    32 => {
                        // Conversão rápida Y8 -> BGRA8888 caso o framebuffer esteja em 32 bpp
                        for y in y0..(y0 + h) {
                            let src_ini = y * self.largura + x0;
                            let dst_ini = y * self.stride_bytes + x0 * 4;
                            for dx in 0..w {
                                let l = src_y8[src_ini + dx];
                                let base = dst_ini + dx * 4;
                                if base + 3 < vram.len() {
                                    vram[base] = l;
                                    vram[base + 1] = l;
                                    vram[base + 2] = l;
                                    vram[base + 3] = 0xFF;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            },
        }
    }

    fn enviar_ioctl_epdc(
        &mut self,
        regiao: MxcfbRect,
        modo: ModoWaveformEpdc,
        marcador: u32,
        aguardar_conclusao: bool,
    ) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            let BackendFb::MmapLinux { fd, .. } = self.backend else {
                return Ok(());
            };

            let (waveform_mode, update_mode, flags) = match modo {
                ModoWaveformEpdc::DuRapidoMenu => {
                    (WAVEFORM_MODE_DU, UPDATE_MODE_PARTIAL, EPDC_FLAG_FORCE_MONOCHROME)
                }
                ModoWaveformEpdc::Gc16PaginaParcial => {
                    (WAVEFORM_MODE_GC16, UPDATE_MODE_PARTIAL, 0)
                }
                ModoWaveformEpdc::Gc16PaginaCompleta => (WAVEFORM_MODE_GC16, UPDATE_MODE_FULL, 0),
            };

            let rex80 = MxcfbUpdateDataRex80 {
                update_region: regiao,
                waveform_mode,
                update_mode,
                update_marker: marcador,
                temp: TEMP_USE_AMBIENT,
                flags,
                dither_mode: 0,
                quant_bit: 0,
                alt_buffer_data: MxcfbAltBufferDataV2::default(),
                hist_bw_waveform_mode: WAVEFORM_MODE_DU,
                hist_gray_waveform_mode: WAVEFORM_MODE_GC16,
            };

            let ok = unsafe {
                match self.abi_detectada {
                    AbiEpdcDetectada::Lab126Rex80 => {
                        libc::ioctl(fd, IOCTL_MXCFB_SEND_UPDATE_REX80 as _, &rex80) == 0
                    }
                    AbiEpdcDetectada::Lab126Rex84 => {
                        let rex84 = MxcfbUpdateDataRex84 {
                            base: rex80,
                            ts_pxp: 0,
                        };
                        libc::ioctl(fd, IOCTL_MXCFB_SEND_UPDATE_REX84 as _, &rex84) == 0
                    }
                    AbiEpdcDetectada::NxpEpdcV2_72 => {
                        let nxp = extrair_nxp_v2(&rex80);
                        libc::ioctl(fd, IOCTL_MXCFB_SEND_UPDATE_NXPV2 as _, &nxp) == 0
                    }
                    AbiEpdcDetectada::NaoTestada => {
                        if libc::ioctl(fd, IOCTL_MXCFB_SEND_UPDATE_REX80 as _, &rex80) == 0 {
                            self.abi_detectada = AbiEpdcDetectada::Lab126Rex80;
                            true
                        } else {
                            let rex84 = MxcfbUpdateDataRex84 {
                                base: rex80,
                                ts_pxp: 0,
                            };
                            if libc::ioctl(fd, IOCTL_MXCFB_SEND_UPDATE_REX84 as _, &rex84) == 0 {
                                self.abi_detectada = AbiEpdcDetectada::Lab126Rex84;
                                true
                            } else {
                                let nxp = extrair_nxp_v2(&rex80);
                                if libc::ioctl(fd, IOCTL_MXCFB_SEND_UPDATE_NXPV2 as _, &nxp) == 0 {
                                    self.abi_detectada = AbiEpdcDetectada::NxpEpdcV2_72;
                                    true
                                } else {
                                    false
                                }
                            }
                        }
                    }
                    AbiEpdcDetectada::SimulacaoMemoria => true,
                }
            };

            if !ok {
                return Err(format!(
                    "MXCFB_SEND_UPDATE rejeitado pelo driver EPDC: {}",
                    std::io::Error::last_os_error()
                ));
            }

            if aguardar_conclusao {
                unsafe {
                    let mut mdata = MxcfbUpdateMarkerData {
                        update_marker: marcador,
                        collision_test: 0,
                    };
                    if libc::ioctl(fd, IOCTL_MXCFB_WAIT_COMPLETE_MARKER as _, &mut mdata) < 0 {
                        let mut m = marcador;
                        let _ = libc::ioctl(fd, IOCTL_MXCFB_WAIT_COMPLETE_U32 as _, &mut m);
                    }
                }
            }
            Ok(())
        }

        #[cfg(not(target_os = "linux"))]
        {
            let _ = (regiao, modo, marcador, aguardar_conclusao);
            Ok(())
        }
    }

    /// Retorna fatia somente-leitura da VRAM simulada (para inspeção em testes unitários).
    pub fn inspecionar_vram_simulada(&self) -> Option<&[u8]> {
        match &self.backend {
            BackendFb::Simulado { vram_y8 } => Some(vram_y8),
            #[cfg(target_os = "linux")]
            _ => None,
        }
    }
}

#[cfg(target_os = "linux")]
fn extrair_nxp_v2(rex: &MxcfbUpdateDataRex80) -> MxcfbUpdateDataNxpV2 {
    MxcfbUpdateDataNxpV2 {
        update_region: rex.update_region,
        waveform_mode: rex.waveform_mode,
        update_mode: rex.update_mode,
        update_marker: rex.update_marker,
        temp: rex.temp,
        flags: rex.flags,
        dither_mode: rex.dither_mode,
        quant_bit: rex.quant_bit,
        alt_buffer_data: rex.alt_buffer_data,
    }
}

impl Drop for DispositivoEpdcFb {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let BackendFb::MmapLinux {
            fd,
            ptr,
            tam_mapeado,
        } = self.backend
        {
            unsafe {
                if !ptr.is_null() && tam_mapeado > 0 {
                    let _ = libc::munmap(ptr as *mut libc::c_void, tam_mapeado);
                }
                if fd >= 0 {
                    let _ = libc::close(fd);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanhos_structs_ioctl_mxcfb_exatos() {
        assert_eq!(std::mem::size_of::<MxcfbRect>(), 16);
        assert_eq!(std::mem::size_of::<MxcfbAltBufferDataV2>(), 28);
        assert_eq!(std::mem::size_of::<MxcfbUpdateDataNxpV2>(), 72);
        assert_eq!(std::mem::size_of::<MxcfbUpdateDataRex80>(), 80);
        assert_eq!(std::mem::size_of::<MxcfbUpdateDataRex84>(), 84);
        assert_eq!(BYTES_BUFFER_Y8_PW4, 1_552_256);
    }

    #[test]
    fn simulacao_atualiza_regiao_du_e_gc16() {
        let mut fb = DispositivoEpdcFb::novo_simulado();
        let mut quadro = vec![0xFFu8; BYTES_BUFFER_Y8_PW4];
        quadro[0] = 0x11;
        let m1 = fb
            .apresentar_regiao_y8(
                &quadro,
                MxcfbRect {
                    top: 0,
                    left: 0,
                    width: 1072,
                    height: 140,
                },
                ModoWaveformEpdc::DuRapidoMenu,
                false,
            )
            .unwrap();
        assert_eq!(m1, 1);
        assert_eq!(fb.estatisticas.refreshes_du, 1);
        assert_eq!(fb.inspecionar_vram_simulada().unwrap()[0], 0x11);
    }
}
