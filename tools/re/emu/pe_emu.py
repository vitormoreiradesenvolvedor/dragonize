"""Run one function of a 32-bit Windows driver under unicorn.

    from pe_emu import Emu
    e = Emu('/path/driver.exe')
    e.stub(0x6474f0)            # a global function pointer: point it at a stub that returns
    out = e.call(0x48be50, ecx=this, args=[a, b], conv='thiscall')

Imports are not resolved. A call into an unmapped page stops the run with its address, so a
function that needs one says which, and `stub` covers it.
"""
import struct
import sys

import pefile
from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_HOOK_MEM_UNMAPPED
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESP,
                               UC_X86_REG_EIP, UC_X86_REG_EBP, UC_X86_REG_FS_BASE)

STACK, STACK_SIZE = 0x0f000000, 0x00400000
HEAP, HEAP_SIZE = 0x20000000, 0x01000000
STUBS = 0x30000000
END = 0x3ffff000
TEB = 0x3fff0000


class Emu:
    def __init__(self, path):
        pe = pefile.PE(path, fast_load=True)
        self.base = pe.OPTIONAL_HEADER.ImageBase
        size = (pe.OPTIONAL_HEADER.SizeOfImage + 0xfff) & ~0xfff
        self.uc = uc = Uc(UC_ARCH_X86, UC_MODE_32)
        uc.mem_map(self.base, size)
        uc.mem_write(self.base, pe.get_memory_mapped_image()[:size])
        uc.mem_map(STACK, STACK_SIZE)
        uc.mem_map(HEAP, HEAP_SIZE)
        uc.mem_map(STUBS, 0x1000)
        uc.mem_map(END, 0x1000)
        uc.mem_map(TEB, 0x1000)
        self.heap = HEAP
        self.stubs = {}
        self.calls = []
        self.fault = None
        uc.hook_add(UC_HOOK_CODE, self._stub, begin=STUBS, end=STUBS + 0xfff)
        uc.hook_add(UC_HOOK_MEM_UNMAPPED, self._unmapped)

    def _unmapped(self, uc, access, addr, size, value, data):
        self.fault = (access, addr, uc.reg_read(UC_X86_REG_EIP))
        return False

    def _stub(self, uc, addr, size, data):
        name, ret, pop, fn = self.stubs[addr]
        esp = uc.reg_read(UC_X86_REG_ESP)
        back = struct.unpack('<I', uc.mem_read(esp, 4))[0]
        args = [struct.unpack('<I', uc.mem_read(esp + 4 + 4 * i, 4))[0] for i in range(4)]
        self.calls.append((name, args))
        if fn is not None:
            ret = fn(self, args)
        uc.reg_write(UC_X86_REG_EAX, ret)
        uc.reg_write(UC_X86_REG_ESP, esp + 4 + pop)
        uc.reg_write(UC_X86_REG_EIP, back)

    def stub(self, slot, name='stub', ret=0, pop=0, fn=None):
        """Write a stub's address into a function-pointer slot (cdecl: pop=0). `fn(emu, args)`,
        when given, does the work of the function and returns its result."""
        at = STUBS + 0x10 * len(self.stubs)
        self.uc.mem_write(at, b'\xc3')
        self.stubs[at] = (name, ret, pop, fn)
        self.uc.mem_write(slot, struct.pack('<I', at))
        return at

    def alloc(self, data_or_size):
        data = bytes(data_or_size) if not isinstance(data_or_size, int) else bytes(data_or_size)
        at = self.heap
        self.uc.mem_write(at, data)
        self.heap += (len(data) + 0x10f) & ~0xf
        return at

    def read(self, at, n):
        return bytes(self.uc.mem_read(at, n))

    def imports(self, path):
        """{name: IAT slot} of the module's imports."""
        pe = pefile.PE(path)
        return {i.name.decode(): i.address for d in getattr(pe, 'DIRECTORY_ENTRY_IMPORT', []) for i in d.imports if i.name}

    @staticmethod
    def memcpy(e, a):
        dst, src, n = a[:3]
        e.uc.mem_write(dst, bytes(e.uc.mem_read(src, n)))
        return dst

    def call(self, fn, args=(), ecx=0, edx=0, conv='cdecl'):
        uc = self.uc
        esp = STACK + STACK_SIZE - 0x1000
        for a in reversed(args):
            esp -= 4
            uc.mem_write(esp, struct.pack('<I', a))
        esp -= 4
        uc.mem_write(esp, struct.pack('<I', END))
        uc.reg_write(UC_X86_REG_ESP, esp)
        uc.reg_write(UC_X86_REG_EBP, 0)
        uc.reg_write(UC_X86_REG_ECX, ecx)
        uc.reg_write(UC_X86_REG_EDX, edx)
        self.fault = None
        try:
            uc.emu_start(fn, END, count=50_000_000)
        except UcError as err:
            raise RuntimeError(f'{err} at {uc.reg_read(UC_X86_REG_EIP):#x}, fault {self.fault}') from None
        return uc.reg_read(UC_X86_REG_EAX)
