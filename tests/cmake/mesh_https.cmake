# mesh_https.cmake
# The C++ tests of the Mesh https binding (docs/adr/0107, D2). Included from
# tests/CMakeLists.txt inside its SCE_ENABLE_MESH block, where MESH_TEST_DIR
# and apply_sce_test_policies are defined.
#
#   mesh_https_client_verification
#       The client (mesh/transports/HttpsClient.h) against a mailbox in this
#       process and against scripted answers: no network, every platform.
#   mesh_https_client_core_verification
#       The client's core (mesh/transports/HttpsClientCore.h, docs/adr/0181
#       D7) over its inputs and the effects each gives: no thread, no clock,
#       no transport, every platform.
#   mesh_https_fresh_step_verification
#       The C++ rules of the freshness step (mesh/transports/HttpsFreshStep.h,
#       docs/adr/0181 D6) against the corpus the Rust rules write
#       (tests/mesh_corpora/https_fresh_step_corpus.json): every platform.
#   mesh_https_client_core_corpus_verification
#       The client's core held to the Rust core's trace
#       (tests/mesh_corpora/https_client_core_corpus.json, docs/adr/0181 D7) and to
#       the status table both cores read (tests/mesh/https_status_classes.json,
#       D13), on libsodium for the runs that sign and verify: where the build
#       found it.
#   mesh_https_instance_open_router_verification
#   mesh_https_instance_closed_router_verification
#   mesh_https_instance_retry_router_verification
#       The generated router of an instance of an open machine (docs/adr/0181
#       D3, D8 and D9), of the same machine running once, and of it running
#       once under a retry policy (D12), with its client over a transport the
#       test scripts: every platform.
#   mesh_https_open_instance_cross_language
#       A Rust instance of an open machine and the generated C++ one, each
#       against the Rust server of sce-rust-mesh (docs/adr/0181, step 7),
#       under bearer, install and, where libsodium was found, key: where the
#       build found cargo and built the libcurl adapter.
#   mesh_https_signature_verification
#       The client's message signatures (mesh/transports/HttpsSignature.h,
#       docs/adr/0109 D9) against a signing server in this process, on
#       libsodium: where the build found it.
#   mesh_https_curl_adapter_conformance
#       The libcurl adapter held to the conformance kit, when the adapter is
#       built (cmake/SCEMeshHttps.cmake) and OpenSSL, the kit's TLS, is found.
#   mesh_https_winhttp_adapter_conformance
#       The WinHTTP adapter held to the kit, on Windows, on the same terms.
#       Its cases write the local machine's Root store, so it runs as an
#       administrator (a hosted Windows runner is one).

if(NOT TARGET Threads::Threads)
    find_package(Threads REQUIRED)
endif()

# The wire's other half in this process: the mailbox a server keeps for one
# client, and the port answered by it with no socket.
add_library(sce_mesh_https_mailbox STATIC
    ${MESH_TEST_DIR}/https_kit/Mailbox.cpp
)
target_include_directories(sce_mesh_https_mailbox
    PUBLIC
        ${MESH_TEST_DIR}
        ${CMAKE_SOURCE_DIR}/sce/include
)
target_link_libraries(sce_mesh_https_mailbox
    PUBLIC
        sce_mesh_common
        Threads::Threads
)
target_compile_features(sce_mesh_https_mailbox PUBLIC cxx_std_17)

add_executable(mesh_https_client_test
    ${MESH_TEST_DIR}/HttpsClientTest.cpp
)
target_link_libraries(mesh_https_client_test
    PRIVATE
        sce_mesh_https_mailbox
        GTest::gtest_main
)
# The corpus of instance ids the Rust rule is read against too (docs/adr/0181,
# D3).
target_compile_definitions(mesh_https_client_test
    PRIVATE
        SCE_HTTPS_INSTANCE_IDS_PATH="${CMAKE_SOURCE_DIR}/tests/mesh/instance_ids.json"
)
apply_sce_test_policies(mesh_https_client_test)
add_test(NAME mesh_https_client_verification COMMAND mesh_https_client_test)

# The client's core on its own: each case a trace of inputs and the effects
# each gave, with nothing for the core to wait on.
add_executable(mesh_https_client_core_test
    ${MESH_TEST_DIR}/HttpsClientCoreTest.cpp
)
target_link_libraries(mesh_https_client_core_test
    PRIVATE
        sce_mesh_common
        Threads::Threads
        GTest::gtest_main
)
apply_sce_test_policies(mesh_https_client_core_test)
add_test(NAME mesh_https_client_core_verification COMMAND mesh_https_client_core_test)

# The freshness step's rules, restated in C++, held to the corpus the proved
# Rust rules write (docs/adr/0181, D6).
add_executable(mesh_https_fresh_step_test
    ${MESH_TEST_DIR}/HttpsFreshStepTest.cpp
)
target_link_libraries(mesh_https_fresh_step_test
    PRIVATE
        sce_mesh_common
        GTest::gtest_main
)
target_compile_definitions(mesh_https_fresh_step_test
    PRIVATE
        SCE_HTTPS_FRESH_STEP_CORPUS_PATH="${CMAKE_SOURCE_DIR}/tests/mesh_corpora/https_fresh_step_corpus.json"
)
apply_sce_test_policies(mesh_https_fresh_step_test)
add_test(NAME mesh_https_fresh_step_verification COMMAND mesh_https_fresh_step_test)

# The generated router of `phone` (tests/mesh/https_instance), once as an
# instance of an open machine, once as a machine that runs once, and once as
# that machine under a retry policy: one source against the router each deploy
# generates, with SCE_HTTPS_INSTANCE_CLOSED for the second and
# SCE_HTTPS_INSTANCE_RETRY for the third (docs/adr/0181, D3, D8, D9 and D12).
foreach(_SCE_HTTPS_PHONE open closed retry)
    set(_SCE_HTTPS_PHONE_OUT "${CMAKE_CURRENT_BINARY_DIR}/mesh_https_instance_${_SCE_HTTPS_PHONE}_generated")
    sce_mesh_fixture_generations(_SCE_HTTPS_PHONE_HEADERS
        OUTPUT_DIR "${_SCE_HTTPS_PHONE_OUT}"
        MACHINES phone
        SOURCE_DIR "${MESH_TEST_DIR}/https_instance"
        DEPLOY "${MESH_TEST_DIR}/https_instance/deploy_${_SCE_HTTPS_PHONE}.yaml"
        LABEL "Mesh https instance (${_SCE_HTTPS_PHONE})")
    add_executable(mesh_https_instance_${_SCE_HTTPS_PHONE}_test
        ${MESH_TEST_DIR}/HttpsInstanceRouterTest.cpp
        ${_SCE_HTTPS_PHONE_HEADERS}
    )
    target_include_directories(mesh_https_instance_${_SCE_HTTPS_PHONE}_test
        PRIVATE
            ${CMAKE_SOURCE_DIR}/sce/include
            "${_SCE_HTTPS_PHONE_OUT}"
            ${MESH_TEST_DIR}
    )
    target_link_libraries(mesh_https_instance_${_SCE_HTTPS_PHONE}_test
        PRIVATE
            sce_base
            sce_mesh_common
            Threads::Threads
            GTest::gtest_main
    )
    if(_SCE_HTTPS_PHONE STREQUAL "closed")
        target_compile_definitions(mesh_https_instance_closed_test PRIVATE SCE_HTTPS_INSTANCE_CLOSED)
    endif()
    if(_SCE_HTTPS_PHONE STREQUAL "retry")
        target_compile_definitions(mesh_https_instance_retry_test PRIVATE SCE_HTTPS_INSTANCE_RETRY)
    endif()
    target_compile_features(mesh_https_instance_${_SCE_HTTPS_PHONE}_test PRIVATE cxx_std_17)
    apply_sce_test_policies(mesh_https_instance_${_SCE_HTTPS_PHONE}_test)
    add_test(NAME mesh_https_instance_${_SCE_HTTPS_PHONE}_router_verification
             COMMAND mesh_https_instance_${_SCE_HTTPS_PHONE}_test)
    set_tests_properties(mesh_https_instance_${_SCE_HTTPS_PHONE}_router_verification PROPERTIES TIMEOUT 60)
endforeach()

# The client's message signatures (docs/adr/0109, D9): RFC 9421's Ed25519
# example, the request vector the Rust server verifies, and a client under
# `verify:` that takes nothing of an altered or replayed response. On
# libsodium through the host's crypto, so built only where the build found it
# (cmake/SCEHostCose.cmake).
if(TARGET sce_host_cose)
    add_executable(mesh_https_signature_test
        ${MESH_TEST_DIR}/HttpsSignatureTest.cpp
    )
    target_link_libraries(mesh_https_signature_test
        PRIVATE
            sce_mesh_common
            sce_host_cose
            GTest::gtest_main
    )
    target_compile_definitions(mesh_https_signature_test
        PRIVATE
            SCE_HTTPS_SIGNATURE_VECTOR_PATH="${CMAKE_SOURCE_DIR}/tests/mesh/https_signature_cross_language.json"
    )
    apply_sce_test_policies(mesh_https_signature_test)
    add_test(NAME mesh_https_signature_verification COMMAND mesh_https_signature_test)

    # The client's core replayed over the runs of the Rust core's own tests
    # (docs/adr/0181, D7); the runs that sign and verify need the host's crypto.
    add_executable(mesh_https_client_core_corpus_test
        ${MESH_TEST_DIR}/HttpsClientCoreCorpusTest.cpp
    )
    target_link_libraries(mesh_https_client_core_corpus_test
        PRIVATE
            sce_mesh_common
            sce_host_cose
            GTest::gtest_main
    )
    target_compile_definitions(mesh_https_client_core_corpus_test
        PRIVATE
            SCE_HTTPS_CLIENT_CORE_CORPUS_PATH="${CMAKE_SOURCE_DIR}/tests/mesh_corpora/https_client_core_corpus.json"
            SCE_HTTPS_STATUS_CLASSES_PATH="${CMAKE_SOURCE_DIR}/tests/mesh/https_status_classes.json"
    )
    apply_sce_test_policies(mesh_https_client_core_corpus_test)
    add_test(NAME mesh_https_client_core_corpus_verification COMMAND mesh_https_client_core_corpus_test)
else()
    message(STATUS "SCE: libsodium was not found; mesh_https_signature_verification and "
                   "mesh_https_client_core_corpus_verification are not registered")
endif()

# The conformance kit: a TLS server of the wire, an explicit CONNECT proxy and
# a TLS-inspecting proxy, on OpenSSL. Built only where an adapter is there to
# hold to it.
if(TARGET sce_mesh_https_curl OR TARGET sce_mesh_https_winhttp)
    find_package(OpenSSL 1.1.1 QUIET)
    if(OPENSSL_FOUND)
        add_library(sce_mesh_https_kit STATIC
            ${MESH_TEST_DIR}/https_kit/HttpsKit.cpp
        )
        target_link_libraries(sce_mesh_https_kit
            PUBLIC
                sce_mesh_https_mailbox
                OpenSSL::SSL
                OpenSSL::Crypto
        )
        if(WIN32)
            target_link_libraries(sce_mesh_https_kit PUBLIC ws2_32)
        endif()

        if(TARGET sce_mesh_https_curl)
            add_executable(mesh_https_curl_adapter_test
                ${MESH_TEST_DIR}/HttpsCurlAdapterTest.cpp
            )
            target_link_libraries(mesh_https_curl_adapter_test
                PRIVATE
                    sce_mesh_https_kit
                    sce_mesh_https_curl
                    GTest::gtest_main
            )
            apply_sce_test_policies(mesh_https_curl_adapter_test)
            add_test(NAME mesh_https_curl_adapter_conformance COMMAND mesh_https_curl_adapter_test)
        endif()

        if(TARGET sce_mesh_https_winhttp)
            add_executable(mesh_https_winhttp_adapter_test
                ${MESH_TEST_DIR}/HttpsWinHttpAdapterTest.cpp
            )
            target_link_libraries(mesh_https_winhttp_adapter_test
                PRIVATE
                    sce_mesh_https_kit
                    sce_mesh_https_winhttp
                    crypt32
                    GTest::gtest_main
            )
            apply_sce_test_policies(mesh_https_winhttp_adapter_test)
            add_test(NAME mesh_https_winhttp_adapter_conformance COMMAND mesh_https_winhttp_adapter_test)
        endif()
    else()
        message(STATUS "SCE: OpenSSL was not found; the Mesh https adapters' conformance kit is not built, "
                       "so no adapter conformance test is registered")
    endif()
endif()

# The cross-language test of an instance of an open machine (docs/adr/0181,
# step 7): a Rust instance and the generated C++ one (tests/mesh/open_instances,
# the router of `phone` from each deploy_<authenticator>.yaml) run one scenario
# each against the Rust server of sce-rust-mesh's example
# https_open_instances, and what the server saw and what each instance was told
# are held to one list (the example https_open_instances_cross_language,
# backends/rust/mesh/examples). Registered where the build found
# cargo as cmake/SCEBuildLowering.cmake finds it and built the libcurl adapter
# the C++ instance carries its exchanges on; under `key` only where libsodium
# was found, whose crypto signs its requests.
if(SCE_CARGO AND SCE_RUST_RELEASE AND TARGET sce_mesh_https_curl)
    set(_SCE_OPEN_INSTANCES "")
    foreach(_SCE_OPEN_AUTH bearer install key)
        if(_SCE_OPEN_AUTH STREQUAL "key" AND NOT TARGET sce_host_cose)
            continue()
        endif()
        set(_SCE_OPEN_TARGET mesh_https_open_instance_${_SCE_OPEN_AUTH})
        set(_SCE_OPEN_OUT "${CMAKE_CURRENT_BINARY_DIR}/${_SCE_OPEN_TARGET}_generated")
        sce_mesh_fixture_generations(_SCE_OPEN_HEADERS
            OUTPUT_DIR "${_SCE_OPEN_OUT}"
            MACHINES phone
            SOURCE_DIR "${MESH_TEST_DIR}/open_instances"
            DEPLOY "${MESH_TEST_DIR}/open_instances/deploy_${_SCE_OPEN_AUTH}.yaml"
            LABEL "Mesh https open instance (${_SCE_OPEN_AUTH})")
        add_executable(${_SCE_OPEN_TARGET}
            ${MESH_TEST_DIR}/open_instances/OpenInstance.cpp
            ${_SCE_OPEN_HEADERS}
        )
        target_include_directories(${_SCE_OPEN_TARGET}
            PRIVATE
                ${CMAKE_SOURCE_DIR}/sce/include
                "${_SCE_OPEN_OUT}"
                ${MESH_TEST_DIR}
        )
        target_link_libraries(${_SCE_OPEN_TARGET}
            PRIVATE
                sce_base
                sce_mesh_common
                sce_mesh_https_curl
                Threads::Threads
        )
        if(_SCE_OPEN_AUTH STREQUAL "key")
            target_link_libraries(${_SCE_OPEN_TARGET} PRIVATE sce_host_cose)
            target_compile_definitions(${_SCE_OPEN_TARGET} PRIVATE SCE_OPEN_INSTANCE_SIGNS)
        endif()
        target_compile_features(${_SCE_OPEN_TARGET} PRIVATE cxx_std_17)
        apply_sce_test_policies(${_SCE_OPEN_TARGET})
        string(TOUPPER "${_SCE_OPEN_AUTH}" _SCE_OPEN_UPPER)
        list(APPEND _SCE_OPEN_INSTANCES "-DSCE_OPEN_INSTANCE_${_SCE_OPEN_UPPER}=$<TARGET_FILE:${_SCE_OPEN_TARGET}>")
    endforeach()
    add_test(NAME mesh_https_open_instance_cross_language
             COMMAND "${CMAKE_COMMAND}"
                     "-DSCE_SOURCE_ROOT=${CMAKE_SOURCE_DIR}"
                     "-DSCE_CARGO=${SCE_CARGO}"
                     "-DSCE_RUST_RELEASE=${SCE_RUST_RELEASE}"
                     ${_SCE_OPEN_INSTANCES}
                     -P "${MESH_TEST_DIR}/open_instances/run.cmake")
    # Its first run builds sce-rust-mesh's https programs.
    set_tests_properties(mesh_https_open_instance_cross_language PROPERTIES TIMEOUT 1800)
else()
    message(STATUS "SCE: mesh_https_open_instance_cross_language is not registered: it needs the cargo "
                   "cmake/SCEBuildLowering.cmake finds and the libcurl adapter (cmake/SCEMeshHttps.cmake)")
endif()
