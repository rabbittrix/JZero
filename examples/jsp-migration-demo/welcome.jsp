<%@ page
    language="java"
    contentType="text/html; charset=UTF-8"
    session="true"
    errorPage="error.jsp"
    import="java.util.List,com.example.User,com.example.Order,com.example.OrderLine,com.example.Authz,com.example.CatalogService"
%>
<%@ taglib prefix="c" uri="jakarta.tags.core" %>
<%@ taglib prefix="fn" uri="jakarta.tags.functions" %>
<%@ include file="_fragments/session-guard.jspf" %>

<html>
<head>
  <title>Welcome — legacy storefront</title>
</head>
<body>
  <%-- Tight coupling: page scope + request + session in one flow --%>
  <%
    final String tenant = (String) application.getAttribute("tenantId");
    if (tenant == null) {
      throw new IllegalStateException("tenant not bound in ServletContext");
    }

    Long userId = (Long) session.getAttribute("authenticatedUserId");
    if (userId == null) {
      userId = Long.valueOf(request.getParameter("uid"));
      session.setAttribute("authenticatedUserId", userId);
    }

    User user = userService.findById(userId);
    if (user == null) {
      response.sendRedirect("login.jsp?return=welcome.jsp");
      return;
    }

  String role = Authz.roleFor(user, tenant);
  request.setAttribute("user", user);
  request.setAttribute("role", role);

    if (user.isActive()) {
      userService.updateLastLogin(user.getId());
    } else {
  %>
      <div class="banner banner--locked">Account pending review.</div>
  <%
      return;
    }

    List<Order> orders = orderService.listOpenOrders(user.getId(), tenant);
    double cartTotal = 0;
    for (int i = 0; i < orders.size(); i = i + 1) {
      Order o = orders.get(i);
      if (!o.isCancelled()) {
        cartTotal = cartTotal + o.getTotalCents() / 100.0;
      }
    }
    request.setAttribute("openOrderCount", orders.size());
    request.setAttribute("cartTotal", cartTotal);

    if (cartTotal > 5000 && !Authz.canPlaceHighValueOrder(role)) {
  %>
      <p class="warn">High cart value (<%= String.format("%.2f", cartTotal) %>) — manager approval required.</p>
  <%
    }
  %>

  <jsp:include page="includes/recent-orders.jsp" flush="true">
    <jsp:param name="maxRows" value="5"/>
    <jsp:param name="tenant" value="<%= tenant %>"/>
  </jsp:include>

  <h1>Welcome, <%= user.getName() %></h1>
  <p>Tenant <code><%= tenant %></code> — role <strong><%= role %></strong></p>
  <p>EL (same request attributes): ${user.email} — ${role}</p>
  <p>Orders in flight: ${openOrderCount} (scriptlet total $<%= cartTotal %>)</p>

  <jsp:useBean id="cart" class="com.example.ShoppingCart" scope="session"/>
  <jsp:setProperty name="cart" property="ownerId" value="<%= user.getId() %>"/>

  <table border="1" cellpadding="4">
    <tr><th>SKU</th><th>Qty</th><th>Price</th></tr>
    <c:forEach items="${cart.lines}" var="line" varStatus="st">
      <c:choose>
        <c:when test="${line.quantity > 99}">
          <tr class="bulk">
            <td>${line.sku}</td>
            <td>${line.quantity}</td>
            <td>${catalog.price(line.sku, tenant)}</td>
          </tr>
        </c:when>
        <c:otherwise>
          <tr>
            <td>${fn:escapeXml(line.sku)}</td>
            <td>${line.quantity}</td>
            <td><%= CatalogService.formatMoney(line.getUnitCents(), tenant) %></td>
          </tr>
        </c:otherwise>
      </c:choose>
    </c:forEach>
    <c:if test="${empty cart.lines}">
      <tr><td colspan="3">No lines — EL says cart is empty.</td></tr>
    </c:if>
  </table>

  <%
    if (request.getParameter("debug") != null) {
      out.println("<!-- legacy debug dump -->");
      for (Order o : orders) {
        out.println("<pre>order=" + o.getId() + " lines=" + o.getLineCount() + "</pre>");
      }
    }
  %>

  <%@ include file="_fragments/footer-metrics.jspf" %>
</body>
</html>