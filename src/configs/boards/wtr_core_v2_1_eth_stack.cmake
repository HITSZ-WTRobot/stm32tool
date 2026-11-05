
# CubeMX hard-codes the EthIf stack to 350 bytes; CMSIS-RTOS V2 needs 1024 here.
# Patch during configuration and track the generated source so the next build
# reapplies the patch after CubeMX regeneration. Only write when the value changes.
set(ETHERNETIF_SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/LWIP/Target/ethernetif.c")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${ETHERNETIF_SOURCE}")
file(READ "${ETHERNETIF_SOURCE}" ETHERNETIF_CONTENT)
set(ETHERNETIF_STACK_PATTERN
        "(^|\n)([ \t]*#[ \t]*define[ \t]+INTERFACE_THREAD_STACK_SIZE)[ \t]+[^\r\n]*")
string(REGEX MATCHALL "${ETHERNETIF_STACK_PATTERN}" ETHERNETIF_STACK_DEFINITIONS "${ETHERNETIF_CONTENT}")
list(LENGTH ETHERNETIF_STACK_DEFINITIONS ETHERNETIF_STACK_DEFINITION_COUNT)
if (NOT ETHERNETIF_STACK_DEFINITION_COUNT EQUAL 1)
    message(FATAL_ERROR "Expected exactly one INTERFACE_THREAD_STACK_SIZE definition in ${ETHERNETIF_SOURCE}")
endif ()
string(REGEX REPLACE "${ETHERNETIF_STACK_PATTERN}" "\\1\\2 ( 1024 )"
        ETHERNETIF_PATCHED_CONTENT "${ETHERNETIF_CONTENT}")
if (NOT "${ETHERNETIF_CONTENT}" STREQUAL "${ETHERNETIF_PATCHED_CONTENT}")
    file(WRITE "${ETHERNETIF_SOURCE}" "${ETHERNETIF_PATCHED_CONTENT}")
    message(STATUS "Patched EthIf thread stack size to 1024 bytes")
endif ()
