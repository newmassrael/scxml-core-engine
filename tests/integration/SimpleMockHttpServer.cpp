// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

#include "SimpleMockHttpServer.h"

#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>

#include <chrono>
#include <cstring>
#include <iostream>

#include "common/TestUtils.h"
#include <sstream>
#include <thread>

#include "common/Logger.h"
#include "core/LogMacros.h"

namespace SCE {

SimpleMockHttpServer::SimpleMockHttpServer() = default;

SimpleMockHttpServer::~SimpleMockHttpServer() {
    stop();
}

std::string SimpleMockHttpServer::start() {
    if (running_) {
        return serverUrl_;
    }

    // Create socket
    serverSocket_ = socket(AF_INET, SOCK_STREAM, 0);
    if (serverSocket_ < 0) {
        Logger::error("SimpleMockHttpServer: Failed to create socket");
        return "";
    }

    // Set socket options
    int opt = 1;
    if (setsockopt(serverSocket_, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt)) < 0) {
        Logger::warn("SimpleMockHttpServer: Failed to set SO_REUSEADDR");
    }

    // Set socket to non-blocking mode
    int flags = fcntl(serverSocket_, F_GETFL, 0);
    if (flags < 0 || fcntl(serverSocket_, F_SETFL, flags | O_NONBLOCK) < 0) {
        Logger::warn("SimpleMockHttpServer: Failed to set non-blocking mode");
    }

    // Bind to port 0, which the kernel answers with a port no one holds, and
    // read back the one it assigned. Probing a range for a free port and then
    // binding it raced every other process on the host between the two calls.
    struct sockaddr_in serverAddr{};
    serverAddr.sin_family = AF_INET;
    serverAddr.sin_addr.s_addr = INADDR_ANY;
    serverAddr.sin_port = htons(0);

    if (bind(serverSocket_, (struct sockaddr *)&serverAddr, sizeof(serverAddr)) < 0) {
        SCE_LOG_ERROR("SimpleMockHttpServer: Failed to bind to a kernel-assigned port");
        close(serverSocket_);
        serverSocket_ = -1;
        return "";
    }

    struct sockaddr_in boundAddr{};
    socklen_t boundLength = sizeof(boundAddr);
    if (getsockname(serverSocket_, (struct sockaddr *)&boundAddr, &boundLength) < 0) {
        SCE_LOG_ERROR("SimpleMockHttpServer: Failed to read the port the kernel assigned");
        close(serverSocket_);
        serverSocket_ = -1;
        return "";
    }
    port_ = ntohs(boundAddr.sin_port);

    // Start listening
    if (listen(serverSocket_, 5) < 0) {
        SCE_LOG_ERROR("SimpleMockHttpServer: Failed to listen on port {}", port_);
        close(serverSocket_);
        serverSocket_ = -1;
        return "";
    }

    // Generate server URL
    serverUrl_ = "http://127.0.0.1:" + std::to_string(port_);

    // Start server thread
    running_ = true;
    serverThread_ = std::make_unique<std::thread>(&SimpleMockHttpServer::serverLoop, this);

    SCE_LOG_DEBUG("SimpleMockHttpServer: Started on {}", serverUrl_);
    return serverUrl_;
}

void SimpleMockHttpServer::stop() {
    if (!running_) {
        return;
    }

    // The socket is non-blocking and the accept loop polls it, so the loop
    // sees the flag within one poll.
    running_ = false;

    // Wait for server thread to finish
    if (serverThread_ && serverThread_->joinable()) {
        serverThread_->join();
    }
    serverThread_.reset();

    // Closed once the loop that reads the descriptor has ended: closed before,
    // the loop read it while it was written, and could accept on whatever file
    // the process opened under the same number in between.
    if (serverSocket_ >= 0) {
        close(serverSocket_);
        serverSocket_ = -1;
    }

    Logger::debug("SimpleMockHttpServer: Stopped");
}

void SimpleMockHttpServer::serverLoop() {
    while (running_) {
        struct sockaddr_in clientAddr{};
        socklen_t clientAddrLen = sizeof(clientAddr);

        int clientSocket = accept(serverSocket_, (struct sockaddr *)&clientAddr, &clientAddrLen);
        if (clientSocket < 0) {
            if (errno == EAGAIN || errno == EWOULDBLOCK) {
                // No connection available, wait a bit and try again
                std::this_thread::sleep_for(SCE::Test::Utils::POLL_INTERVAL_MS);
                continue;
            } else if (running_) {
                SCE_LOG_WARN("SimpleMockHttpServer: Accept failed: {}", strerror(errno));
                break;
            } else {
                // Server is shutting down
                break;
            }
        }

        // Handle request in the same thread (simple implementation)
        handleRequest(clientSocket);
        close(clientSocket);
    }
}

void SimpleMockHttpServer::handleRequest(int clientSocket) {
    char buffer[4096];
    int bytesRead = recv(clientSocket, buffer, sizeof(buffer) - 1, 0);

    if (bytesRead <= 0) {
        return;
    }

    buffer[bytesRead] = '\0';
    std::string request(buffer);

    SCE_LOG_DEBUG("SimpleMockHttpServer: Received request: {}", request.substr(0, request.find('\n')));

    // Generate mock response (simulates successful HTTP POST)
    std::string jsonResponse = R"({
  "args": {},
  "data": "",
  "files": {},
  "form": {},
  "headers": {
    "Content-Type": "application/json",
    "Host": "127.0.0.1:)" + std::to_string(port_) +
                               R"("
  },
  "json": null,
  "origin": "127.0.0.1",
  "url": ")" + serverUrl_ + R"(/post"
})";

    std::string response = generateHttpResponse(jsonResponse);
    send(clientSocket, response.c_str(), response.length(), 0);
}

std::string SimpleMockHttpServer::generateHttpResponse(const std::string &content) {
    std::ostringstream response;
    response << "HTTP/1.1 200 OK\r\n";
    response << "Content-Type: application/json\r\n";
    response << "Content-Length: " << content.length() << "\r\n";
    response << "Connection: close\r\n";
    response << "Access-Control-Allow-Origin: *\r\n";
    response << "\r\n";
    response << content;
    return response.str();
}

}  // namespace SCE