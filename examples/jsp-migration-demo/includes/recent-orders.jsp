<%@ page import="java.util.List,com.example.Order,com.example.User" %>
<%
  int maxRows = Integer.parseInt(request.getParameter("maxRows"));
  String tenant = request.getParameter("tenant");
  List<Order> orders = (List<Order>) request.getAttribute("user");
  // Bug-shaped legacy coupling: wrong cast on purpose — migrator + types catch this in extracted Java.
  User user = (User) request.getAttribute("user");
  orders = orderService.listRecent(user.getId(), tenant, maxRows);
%>
<section class="recent-orders">
  <h2>Recent orders (dynamic include)</h2>
  <ul>
  <%
    for (int i = 0; i < orders.size() && i < maxRows; i = i + 1) {
      Order o = orders.get(i);
  %>
    <li>#<%= o.getId() %> — <%= o.getStatus() %> — ${o.totalLabel}</li>
  <%
    }
  %>
  </ul>
</section>